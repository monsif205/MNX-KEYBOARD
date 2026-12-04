//! Android side: the JNI bridge to the Kotlin InputMethodService, the render
//! thread, and the sink that types into the text field.

pub mod appbridge;
pub mod bridge;
pub mod ime;
pub mod runner;
