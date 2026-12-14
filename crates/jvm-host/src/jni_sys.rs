//! jni_sys — minimal raw JNI Invocation-API FFI.
//!
//! Only the pieces needed to *create* a JVM in-process: the option structs
//! and the `JNI_CreateJavaVM` entry point dlsym'd from `libjvm.so`.
//! Everything after creation (FindClass, method calls, strings, arrays, and
//! `DestroyJavaVM` via the JavaVM interface table) goes through the
//! well-tested `jni` crate, which wraps the same function tables.
//!
//! Note: modern JDKs (17+) export only `JNI_CreateJavaVM` from `libjvm.so`;
//! `DestroyJavaVM` is *not* a standalone symbol there and must be reached
//! through the JavaVM invoke table — exactly what `jni::JavaVM::destroy`
//! does. This matches how PojavLauncher hosts the JVM on Android (see
//! docs/M0/JVM_COMPATIBILITY.md).

#![allow(non_camel_case_types)]

use std::os::raw::{c_char, c_int, c_void};

/// `JavaVMOption` from the JNI specification.
#[repr(C)]
pub struct JavaVMOption {
    /// NUL-terminated option string, e.g. `-Djava.class.path=...`.
    pub optionString: *mut c_char,
    /// Unused by HotSpot; always null here.
    pub extraInfo: *mut c_void,
}

/// `JavaVMInitArgs` from the JNI specification.
#[repr(C)]
pub struct JavaVMInitArgs {
    /// JNI version; 0x00010008 (`JNI_VERSION_1_8`) is the minimum accepted
    /// by JDK 19+ and is accepted by every JDK back to 8 (incl. mobile builds).
    pub version: c_int,
    pub nOptions: c_int,
    pub options: *mut JavaVMOption,
    /// 1 = silently skip options the VM does not recognise (matches launcher
    /// behaviour when forwarding metadata-provided JVM flags).
    pub ignoreUnrecognized: c_char,
}

/// `JNI_CreateJavaVM(JavaVM **pvm, void **penv, void *args)`.
pub type CreateJavaVMFn =
    unsafe extern "C" fn(pvm: *mut *mut c_void, penv: *mut *mut c_void, args: *mut c_void) -> c_int;

/// JNI error codes from the specification (negative `jint` values).
pub fn jni_code_name(rc: c_int) -> &'static str {
    match rc {
        0 => "JNI_OK",
        -1 => "JNI_ERR (unknown error)",
        -2 => "JNI_EDETACHED (thread detached from the VM)",
        -3 => "JNI_EVERSION (wrong JNI version)",
        -4 => "JNI_ENOMEM (not enough memory)",
        -5 => "JNI_EEXIST (VM already created)",
        -6 => "JNI_EINVAL (invalid arguments)",
        _ => "unknown JNI code",
    }
}

/// Minimum JNI version accepted by modern JDKs and by Java 8 builds.
pub const JNI_VERSION_1_8: c_int = 0x0001_0008;
