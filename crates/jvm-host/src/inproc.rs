//! inproc — the **in-process JNI JVM host**, i.e. the Android hosting model,
//! implemented once and verified on desktop JREs (Linux x86_64, OpenJDK 21) so
//! the exact same code path carries over to the mobile OpenJDK builds.
//!
//! Mechanism (identical to PojavLauncher on Android):
//! 1. `dlopen` the JVM shared library of an installed JRE/JDK build
//!    (`libjvm.so` under `lib/server/`).
//! 2. Resolve `JNI_CreateJavaVM` from that library.
//! 3. Create the JVM **inside this process** with launcher-generated options
//!    (`-Djava.class.path=<classpath>`, `-Djava.library.path=<natives>`,
//!    `-Xmx…`, plus the metadata-provided JVM arguments).
//! 4. Drive classes through the JNI interface: FindClass / static method calls /
//!    `main([Ljava/lang/String;)V` — the same entry point the desktop
//!    `java` executable uses for `net.minecraft.client.main.Main`.
//!
//! On Android the JRE comes from a mobile OpenJDK build (bionic, four ABIs)
//! and libjvm is bundled inside the APK; everything else in this module is
//! unchanged. That equivalence is exactly what the tests in this crate and
//! in `tests/live_mojang_in_jvm.rs` demonstrate on real Mojang artifacts.
//!
//! Process-lifetime rule (JNI specification): at most one JVM per process,
//! created and destroyed from the same thread. `InProcessJvm::create`
//! serialises creation with a process-global lock and refuses double-creation
//! with a clear error instead of undefined behaviour.

use aether_foundation::{AetherError, Result};
use jni::objects::{JClass, JObject, JString, JValue, JValueOwned};
use jni::{JNIEnv, JavaVM};
use std::ffi::CString;
use std::os::raw::c_void;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::jni_sys::{jni_code_name, CreateJavaVMFn, JavaVMInitArgs, JavaVMOption, JNI_VERSION_1_8};

/// Serialises JVM create/use/destroy within one process (JNI allows exactly
/// one VM per process; DestroyJavaVM must run from the creating thread).
static JVM_LIFECYCLE: Mutex<()> = Mutex::new(());

// ---------------------------------------------------------------------------
// libjvm.so loading
// ---------------------------------------------------------------------------

/// The loaded JVM library plus the `JNI_CreateJavaVM` entry point we need.
/// The `Library` handle is kept alive for the JVM's whole lifetime —
/// unloading libjvm while a VM exists is undefined behaviour.
pub struct LibJvm {
    _library: libloading::Library,
    create_java_vm: CreateJavaVMFn,
}

impl LibJvm {
    /// `dlopen` a JVM library and resolve the creation entry point.
    /// (`DestroyJavaVM` is deliberately NOT looked up as a symbol: modern
    /// JDKs do not export it from `libjvm.so`; it lives in the JavaVM
    /// interface table and is reached via `jni::JavaVM::destroy`.)
    pub fn load(path: &Path) -> Result<Self> {
        unsafe {
            let library = libloading::Library::new(path).map_err(|e| {
                AetherError::Other(format!("jni: cannot load {}: {e}", path.display()))
            })?;
            let create: CreateJavaVMFn = *library
                .get(b"JNI_CreateJavaVM")
                .map_err(|e| AetherError::Other(format!("jni: JNI_CreateJavaVM not found in {}: {e}", path.display())))?;
            Ok(LibJvm { _library: library, create_java_vm: create })
        }
    }
}

/// Locate a `libjvm.so` for hosting, in this order:
/// 1. `$AETHER_LIBJVM` (explicit override — tests and CI),
/// 2. `$JAVA_HOME/lib/server/libjvm.so`,
/// 3. `/usr/lib/jvm/default-java/lib/server/libjvm.so`,
/// 4. any `/usr/lib/jvm/*/lib/server/libjvm.so` (HotSpot server dir),
/// 5. any `/usr/lib/jvm/*/lib/client/libjvm.so` (Java 8 layout).
///
/// On Android the app passes its bundled mobile-OpenJDK path explicitly,
/// so step 1 is the only branch that runs there.
pub fn locate_libjvm() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("AETHER_LIBJVM") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(home) = std::env::var("JAVA_HOME") {
        candidates.push(Path::new(&home).join("lib/server/libjvm.so"));
    }
    candidates.push(PathBuf::from("/usr/lib/jvm/default-java/lib/server/libjvm.so"));
    if let Ok(entries) = std::fs::read_dir("/usr/lib/jvm") {
        let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        dirs.sort();
        for d in &dirs {
            candidates.push(d.join("lib/server/libjvm.so"));
            candidates.push(d.join("lib/client/libjvm.so"));
        }
    }
    candidates.into_iter().find(|c| c.is_file())
}

// ---------------------------------------------------------------------------
// InProcessJvm
// ---------------------------------------------------------------------------

/// A JVM hosted inside this process. Created from real launcher options;
/// drives classes over JNI; destroyed explicitly from the creating thread.
pub struct InProcessJvm {
    vm: JavaVM,
    lib: LibJvm,
    /// The argv-shaped options this JVM was created with (diagnostics).
    created_with: Vec<String>,
}

impl InProcessJvm {
    /// Create a JVM in-process from launcher-generated options.
    ///
    /// `options` are the same strings the desktop path would pass to the
    /// `java` executable *before* the main class: `-Djava.class.path=…`,
    /// `-Djava.library.path=…`, `-Xmx…`, metadata JVM flags, etc.
    pub fn create(libjvm: &Path, options: &[String]) -> Result<Self> {
        let _guard = JVM_LIFECYCLE
            .lock()
            .map_err(|_| AetherError::Other("jni: lifecycle mutex poisoned".into()))?;

        let lib = LibJvm::load(libjvm)?;

        // Options must outlive the create call; HotSpot copies them.
        let cstrings: Vec<CString> = options
            .iter()
            .map(|o| CString::new(o.as_str()))
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| AetherError::Other(format!("jni: option contains NUL byte: {e}")))?;
        let mut raw_options: Vec<JavaVMOption> = cstrings
            .iter()
            .map(|c| JavaVMOption {
                optionString: c.as_ptr() as *mut std::os::raw::c_char,
                extraInfo: std::ptr::null_mut(),
            })
            .collect();
        let mut args = JavaVMInitArgs {
            version: JNI_VERSION_1_8,
            nOptions: raw_options.len() as std::os::raw::c_int,
            options: raw_options.as_mut_ptr(),
            ignoreUnrecognized: 1,
        };

        let mut vm_ptr: *mut jni::sys::JavaVM = std::ptr::null_mut();
        let mut env_ptr: *mut c_void = std::ptr::null_mut();
        // SAFETY: the CStrings and the option array are alive above; `vm_ptr`
        // and `env_ptr` are valid out-parameters; the VM library stays loaded
        // in `lib` for the lifetime of the returned value.
        let rc = unsafe {
            (lib.create_java_vm)(
                &mut vm_ptr as *mut *mut jni::sys::JavaVM as *mut *mut c_void,
                &mut env_ptr,
                &mut args as *mut JavaVMInitArgs as *mut c_void,
            )
        };
        if rc != 0 {
            return Err(AetherError::Other(format!(
                "jni: JNI_CreateJavaVM failed: rc={rc} ({})",
                jni_code_name(rc)
            )));
        }
        if vm_ptr.is_null() {
            return Err(AetherError::Other("jni: JNI_CreateJavaVM returned null VM".into()));
        }

        // SAFETY: `vm_ptr` is a valid JavaVM handle produced above and the
        // backing library is kept alive in `lib`.
        let vm = unsafe { JavaVM::from_raw(vm_ptr) }
            .map_err(|e| AetherError::Other(format!("jni: JavaVM::from_raw: {e}")))?;
        Ok(InProcessJvm { vm, lib, created_with: options.to_vec() })
    }

    /// The options this JVM was created with (for diagnostics/logging).
    pub fn created_with(&self) -> &[String] {
        &self.created_with
    }

    /// JNIEnv for the current thread (attached; creation thread is always attached).
    fn env(&self) -> Result<JNIEnv<'_>> {
        self.vm
            .get_env()
            .map_err(|e| AetherError::Other(format!("jni: get_env: {e}")))
    }

    /// `java.lang.System.getProperty(key)` — convenience used by smoke tests
    /// and diagnostics (`java.version`, `java.vm.name`, ...).
    pub fn system_property(&self, key: &str) -> Result<String> {
        let mut env = self.env()?;
        let class: JClass = env
            .find_class("java/lang/System")
            .map_err(|e| AetherError::Other(format!("jni: find java/lang/System: {e}")))?;
        let key_string = env
            .new_string(key)
            .map_err(|e| AetherError::Other(format!("jni: new_string: {e}")))?;
        let key_obj: JObject = key_string.into();
        let ret = env
            .call_static_method(
                class,
                "getProperty",
                "(Ljava/lang/String;)Ljava/lang/String;",
                &[JValue::Object(&key_obj)],
            )
            .map_err(|e| {
                let _ = env.exception_clear();
                AetherError::Other(format!("jni: System.getProperty({key}): {e}"))
            })?;
        match ret {
            JValueOwned::Object(o) => {
                if o.is_null() {
                    return Ok(String::new()); // property absent; not an error
                }
                let s: JString = o.into();
                let java_str = env
                    .get_string(&s)
                    .map_err(|e| AetherError::Other(format!("jni: get_string: {e}")))?;
                Ok(java_str.into())
            }
            _ => Err(AetherError::Other("jni: getProperty returned non-object".into())),
        }
    }

    /// Whether the JVM can resolve a class from the current classpath.
    /// A clean negative (Ok(false)) is the classpath-diagnostics primitive.
    pub fn class_exists(&self, binary_name: &str) -> Result<bool> {
        let mut env = self.env()?;
        match env.find_class(binary_name) {
            Ok(_) => Ok(true),
            Err(e) => {
                // Missing class leaves a pending NoClassDefFoundError — clear it
                // so later calls keep working.
                let _ = env.exception_clear();
                let _ = e;
                Ok(false)
            }
        }
    }

    /// If a Java exception is pending on this thread, print it (plus its
    /// stack trace) to this process's **stderr** and return true.
    /// The diagnostic primitive for hosted-main failures: the JNI layer only
    /// reports "Java exception was thrown" — this surfaces the real cause
    /// (NoClassDefFoundError, UnsatisfiedLinkError, GLFW init, ...).
    /// The exception remains pending afterwards (callers may still clear it).
    pub fn describe_pending_exception(&self) -> bool {
        let Ok(env) = self.env() else { return false };
        match env.exception_check() {
            Ok(true) => {
                // Diagnostic output only; the JVM writes the pending
                // exception + backtrace to the process stderr.
                let _res = env.exception_describe();
                true
            }
            _ => false,
        }
    }

    /// Call a static method whose arguments are all Java strings and whose
    /// return value is an object; returns whether the result was non-null.
    /// This is the shape of the real verification call against Mojang code
    /// (e.g. `com.mojang.brigadier.builder.LiteralArgumentBuilder.literal`).
    pub fn call_static_object_with_strings(
        &self,
        class: &str,
        method: &str,
        sig: &str,
        string_args: &[&str],
    ) -> Result<bool> {
        let mut env = self.env()?;
        let class_ref: JClass = env
            .find_class(class)
            .map_err(|e| AetherError::Other(format!("jni: find_class {class}: {e}")))?;
        let arg_objects: Vec<JObject> = string_args
            .iter()
            .map(|a| {
                env.new_string(a.to_string())
                    .map(|s: JString| s.into())
                    .map_err(|e| AetherError::Other(format!("jni: new_string: {e}")))
            })
            .collect::<Result<Vec<JObject>>>()?;
        let values: Vec<JValue> = arg_objects.iter().map(|o| JValue::Object(o)).collect();
        let ret = env
            .call_static_method(class_ref, method, sig, &values)
            .map_err(|e| {
                let _ = env.exception_clear();
                AetherError::Other(format!("jni: {class}.{method}: {e}"))
            })?;
        match ret {
            JValueOwned::Object(o) => Ok(!o.is_null()),
            _ => Ok(false),
        }
    }

    /// Invoke `public static void main(String[] args)` on `class` — the exact
    /// entry point `net.minecraft.client.main.Main` exposes and the desktop
    /// `java` executable calls. Blocking; runs on the calling thread.
    ///
    /// `class` may be given dotted (`net.minecraft.client.main.Main`) or
    /// slashed (`net/minecraft/client/main/Main`); it is normalized to the
    /// internal form `FindClass` requires (a dotted name is the natural
    /// caller-side spelling and previously failed with
    /// `NoClassDefFoundError`).
    pub fn run_main(&self, class: &str, args: &[String]) -> Result<()> {
        let mut env = self.env()?;
        let binary = class.replace('.', "/");
        env.with_local_frame(64, |env| {
            let class_ref: JClass = env.find_class(&binary)?;
            let string_class: JClass = env.find_class("java/lang/String")?;
            let array = env
                .new_object_array(args.len() as i32, string_class, JObject::null())?;
            for (i, a) in args.iter().enumerate() {
                let js: JString = env.new_string(a.as_str())?;
                let obj: JObject = js.into();
                env.set_object_array_element(&array, i as i32, obj)?;
            }
            let array_obj: JObject = array.into();
            env.call_static_method(
                class_ref,
                "main",
                "([Ljava/lang/String;)V",
                &[JValue::Object(&array_obj)],
            )?;
            Ok::<(), jni::errors::Error>(())
        })
        .map_err(|e| AetherError::Other(format!("jni: {class}.main: {e}")))?;
        Ok(())
    }

    /// Destroy the JVM (from the creating thread). The process is then free of
    /// any JVM state; a new one may be created again only in a fresh process
    /// on mobile, where app kill/restart handles it.
    pub fn destroy(self) -> Result<()> {
        let _guard = JVM_LIFECYCLE
            .lock()
            .map_err(|_| AetherError::Other("jni: lifecycle mutex poisoned".into()))?;
        // Move fields out so the drop order is explicit: destroy the VM first
        // (libjvm still loaded), then let the library handle close last.
        let InProcessJvm { vm, lib: _lib, created_with: _ } = self;
        // SAFETY: we are on the creating thread; no other threads are attached;
        // no Rust-side JNI auto-release types are alive at this point.
        unsafe { vm.destroy() }
            .map_err(|e| AetherError::Other(format!("jni: DestroyJavaVM: {e}")))?;
        drop(vm);
        drop(_lib); // dlclose(libjvm.so) only after the VM is gone
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Tests — run against whatever real JRE is installed on the machine
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    /// One JVM per process, one lifecycle test: boot → property → class
    /// lookup (positive + clean negative) → destroy.
    #[test]
    fn in_process_jvm_full_lifecycle() {
        let Some(libjvm) = locate_libjvm() else {
            eprintln!("SKIP in_process_jvm_full_lifecycle: no libjvm.so found (set AETHER_LIBJVM or JAVA_HOME)");
            return;
        };
        eprintln!("  libjvm: {}", libjvm.display());
        let jvm = InProcessJvm::create(&libjvm, &["-Xmx128m".to_string()])
            .expect("in-process JVM must create");

        let version = jvm.system_property("java.version").expect("java.version");
        let vm_name = jvm.system_property("java.vm.name").unwrap_or_default();
        eprintln!("  hosted in-process JVM: java.version={version} java.vm.name={vm_name}");
        assert!(!version.is_empty(), "java.version must not be empty");
        assert!(
            version.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false),
            "java.version must start with a digit, got {version}"
        );

        assert!(jvm.class_exists("java/lang/String").unwrap(), "JDK class must resolve");
        assert!(
            !jvm.class_exists("net/minecraft/definitely/not/There").unwrap(),
            "bogus class must produce a clean negative, not an error"
        );

        jvm.destroy().expect("DestroyJavaVM must succeed");
    }
}
