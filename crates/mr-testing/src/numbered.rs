//! A planted node dimming the colours it reads ([`dimming`]), and the library with a planted post
//! effect of it reading the frame's number: each colour by a number of its own per frame, in
//! every other way the library's vignette.
use mr_core::{Access, Component, DynNode, Io, Library, Port, Read};

/// The planted effect.
pub const NUMBERED: &str = "flickering";

/// Its code for a device.
const WGSL: &str = "
fn $self.flickered(px: vec2<u32>, screen: vec2<u32>, c: Rgb) -> Rgb {
    let k = 1.0 / f32(1u << ($any.view(0u).frame % 4u));
    return Rgb(c.x * k, c.y * k, c.z * k);
}
";

struct Dimming<F> {
    colour: Port,
    by: F,
}

impl<F: Fn(&Io) -> f32 + Send + 'static> DynNode for Dimming<F> {
    fn call(&mut self, _: usize, io: &mut Io) {
        let stored = self.colour.stored.expect("stored");
        let by = (self.by)(io);
        let words: Vec<u32> = (stored.upload)(io.value(0).expect("colours")).iter().map(|w| (f32::from_bits(*w) * by).to_bits()).collect();
        io.put_value(0, (stored.download)(&words, None, stored.held));
    }
}

/// A node giving at output 0 the colours at input 0, of the port `colour`, each times `by` of the
/// call.
pub fn dimming(colour: Port, by: impl Fn(&Io) -> f32 + Send + 'static) -> Box<dyn DynNode> {
    Box::new(Dimming { colour, by })
}

/// `lib` with the effect, last.
pub fn numbered_in(mut lib: Library) -> Library {
    let mut c = lib.component("vignette").expect("an effect");
    let number = mr_parts::frame_numbers().into_iter().find(|n| n.ty == c.inputs[1].ty).expect("its view holds the frame's number");
    c.inputs[1] = c.inputs[1].clone().reads(number.part);
    let all = c.inputs[1].parts.as_ref().map_or(0, |p| (1 << p.parts.len()) - 1);
    let (colour, view) = (c.inputs[0].clone(), c.inputs[1].holding(all).stored.expect("stored"));
    let word = view.fields.iter().find(|f| f.name == number.field).expect("a field of the view").word;
    let new = mr_core::node_maker(move |_| dimming(colour.clone(), move |io| {
        1.0 / (1 << ((view.upload)(io.value(1).expect("a view"))[word] % 4)) as f32
    }));
    c.functions[0].name = "flickered";
    c.functions[0].reads.push(Read::Input { input: 1, how: Access::AtAny });
    c = Component { code: vec![("wgsl", WGSL)], knobs: vec![], new, ..c };
    lib.components_mut().push((NUMBERED, mr_core::component_maker(move || c.clone())));
    lib
}

/// This library with it.
pub fn library() -> Library {
    numbered_in(mr_parts::library())
}
