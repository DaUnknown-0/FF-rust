//! A few .NET things that several files need.
use ff_base::prelude::*;

/// `typeof(name)`, written as in `thunk!`.
pub fn type_of(name: &str) -> Managed { thunk!("call|TorRust.Thunks|Find" => Managed, Str::new(name) => Str) }
/// An IEnumerator that ends at once: what TOR starts instead of the coroutine that Rust runs.
pub fn nothing() -> Managed {
    let list = thunk!("new|System.Collections.ArrayList|" => Managed);
    thunk!("call|System.Collections.ArrayList|GetEnumerator|" => Managed, &list => &Managed)
}
/// JsonSerializer.Deserialize(text, type), trailing commas allowed. Panics on bad text.
pub fn from_json(text: &str, kind: &str) -> Managed {
    let options = thunk!("new|System.Text.Json.JsonSerializerOptions|" => Managed);
    thunk!("set|System.Text.Json.JsonSerializerOptions|AllowTrailingCommas" => (), &options => &Managed, true => bool);
    thunk!("call|System.Text.Json.JsonSerializer|Deserialize|string,System.Type,System.Text.Json.JsonSerializerOptions" => Managed,
        Str::new(text) => Str, &type_of(kind) => &Managed, &options => &Managed)
}
/// Where the DLL of TOR lies.
pub fn tor_dll() -> String {
    let assembly = thunk!("get|System.Type|Assembly" => Managed, &type_of("TheOtherRoles.CustomOption") => &Managed);
    thunk!("get|System.Reflection.Assembly|Location" => Str, &assembly => &Managed).to_string()
}
/// Sets every static field of `class` that points to one of `gone` to null.
pub fn forget_statics(class: &str, gone: &[&Managed]) {
    if il2::own::active() { return il2::own::forget_statics(class, gone); }
    const STATIC_PUBLIC_PRIVATE: i32 = 8 | 16 | 32;
    let fields = thunk!("call|System.Type|GetFields|System.Reflection.BindingFlags" => Managed, &type_of(class) => &Managed, STATIC_PUBLIC_PRIVATE => i32);
    for i in 0..thunk!("get|System.Array|Length" => i32, &fields => &Managed) {
        let f = thunk!("call|System.Array|GetValue|int" => Managed, &fields => &Managed, i => i32);
        let v = thunk!("call|System.Reflection.FieldInfo|GetValue|System.Object" => Managed, &f => &Managed, &Managed::NULL => &Managed);
        if !v.is_null() && gone.iter().any(|g| g.same(&v)) {
            thunk!("call|System.Reflection.FieldInfo|SetValue|System.Object,System.Object" => (), &f => &Managed, &Managed::NULL => &Managed, &Managed::NULL => &Managed);
        }
    }
}
