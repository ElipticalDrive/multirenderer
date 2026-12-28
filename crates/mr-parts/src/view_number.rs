//! The view's number, fed from outside with the values it belongs to: every input node whose
//! type holds it as a part ([`crate::ViewNumber`]) and whose readers read it is set the
//! number, once a run. An input none of whose readers reads it holds no such part and is
//! left as it was, so its readers stay still as the runs go by. Inputs are found by type
//! and by what their value holds; none is named. Whoever feeds a pipeline feeds the number
//! from here: a pipeline by [`number`], values given whole by [`fields`]
//! ([`crate::flown::Given::numbered`]).
use mr_core::{InputElement, Port, CompiledPipeline};

/// The fields to set for the view's number `n` (the first run 1) in a value of `port`'s type
/// made of `element`: none where it holds no number.
pub fn fields(port: &Port, element: &InputElement, n: u32) -> Vec<(String, f64)> {
    let all = crate::view_numbers();
    let held = all.iter().filter(|f| f.ty == port.ty && element.parts.iter().any(|p| p == f.part));
    held.map(|f| (f.field.to_string(), n as f64)).collect()
}

/// Sets the view's number `n` (the first run 1) at every input node of `compiled` whose
/// value holds it; those holding none are left as they were.
pub fn number(compiled: &mut CompiledPipeline, n: u32) -> Result<(), String> {
    let lib = crate::library();
    for (name, ty) in compiled.inputs() {
        let Ok(port) = mr_core::input::stored_type(&lib, &ty) else { continue };
        let Ok(element) = compiled.input_element(&name) else { continue };
        for (field, v) in fields(&port, element, n) {
            compiled.set_input_field(&name, &field, v)?;
        }
    }
    Ok(())
}
