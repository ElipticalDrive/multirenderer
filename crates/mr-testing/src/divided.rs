//! The divided form of a chain of post effects ([`mr_core::pipeline::chain`]): the chain run after the
//! pipeline as a compiled pipeline of its own, compiled from a pipeline made of the chain and of
//! the types it is given, on the values the first compiled pipeline gave out. What the chain as nodes behind
//! the pipeline ([`mr_core::pipeline::Builder::build`]) is held to: the inputs are found by the same rules.
//!
//! A value given from an input node of the pipeline is given as that node states it: with every
//! knob of its type needing recompilation ([`mr_core::InputKnob::recompiles`]) at the value it has
//! there, so what an effect writes is in the form the view asks.
use mr_core::compile::Output;
use mr_core::input::InputElement;
use mr_core::pipeline::{self, BuildsIn as _, Input, Pipeline};
use mr_core::{BuiltPipeline, Library, Options, Port, CompiledPipeline};
use mr_core::pipeline::chain::{Effect, carried, feeding, refined};

/// A value the chain is given: an input node's name in the chain's pipeline, its element and
/// words.
type Given = (String, InputElement, Vec<u32>);

/// The knobs needing recompilation an input node states, by name, with their values.
type Stated = Vec<(String, f64)>;

/// What a chain's pipeline is made for: the types given, what each states, and the place of the one
/// refined.
type MadeFor = (Vec<(InputElement, Stated)>, usize);

/// A chain of post effects and the pipeline running it, made at its first run and kept between
/// runs (holding every effect's history) until [`Chain::restart`], or until the types it is
/// given change.
pub struct Chain {
    lib: Library,
    effects: Vec<Effect>,
    /// The pipeline output it refines, by name; `None`: the only one of the type it refines.
    output: Option<String>,
    /// The pipeline running it, and what it was made for.
    run: Option<(MadeFor, CompiledPipeline)>,
    /// The types of the input nodes met, by name: looked up in the library once.
    types: Vec<(String, Port)>,
}

/// The name of the chain's input node of the `k`th value it is given.
fn given_name(k: usize) -> String {
    format!("given{k}")
}

/// The name of the node of the `k`th effect.
fn effect_id(k: usize) -> String {
    format!("effect{k}")
}

/// The chain's output node.
pub const OUTPUT: &str = "refined";

impl Chain {
    /// The chain of `effects` in this order, their nodes taken from `lib`.
    pub fn new(lib: Library, effects: Vec<Effect>) -> Chain {
        Chain { lib, effects, output: None, run: None, types: vec![] }
    }

    /// The chain refining the pipeline output named `output`; `None`: the only one of the type its
    /// first effect refines.
    pub fn refining(self, output: Option<&str>) -> Chain {
        Chain { output: output.map(Into::into), run: None, ..self }
    }

    /// The pipeline output it refines, by name, where it names one.
    pub fn output(&self) -> Option<&str> {
        self.output.as_deref()
    }

    /// The effects, in order.
    pub fn effects(&self) -> &[Effect] {
        &self.effects
    }

    /// Drops every effect's history: the next run is as the first (the view or the world
    /// jumped, or a feature was switched).
    pub fn restart(&mut self) {
        self.run = None;
    }

    /// Sets knob `knob` of the `at`th effect, kept from the next run on; a history stays.
    pub fn set_knob(&mut self, at: usize, knob: &str, value: f64) -> Result<(), String> {
        let effect = self.effects.get_mut(at).ok_or(format!("the chain has no effect {at}"))?;
        if let Some((_, compiled)) = &mut self.run {
            compiled.set_knob(&effect_id(at), knob, value)?;
        }
        effect.knobs.retain(|(k, _)| k != knob);
        effect.knobs.push((knob.into(), value));
        Ok(())
    }

    /// Which of `outputs` the chain refines ([`refined`]).
    pub fn refines(&self, outputs: &[Output]) -> Result<usize, String> {
        let given: Vec<(String, String)> = outputs.iter().map(|o| (o.name.clone(), o.ty.clone())).collect();
        refined(&self.effects, &self.lib, &given, self.output.as_deref())
    }

    /// The pipeline running the chain on values of the types `given` (in this order, the input
    /// nodes [`given_name`], each stating the knobs beside its type), the first effect refining
    /// the `first`th, its output [`OUTPUT`];
    /// refused when an effect is not in the library, carries no input to its output, or needs a
    /// type nothing given is of (named).
    pub fn built(&self, given: &[(InputElement, Vec<(String, f64)>)], first: usize) -> Result<BuiltPipeline, String> {
        if self.effects.is_empty() {
            return Err("the chain holds no effect".into());
        }
        let s = Pipeline::default();
        let inputs: Vec<Input> = given.iter().enumerate().map(|(k, (g, stated))| {
            stated.iter().fold(s.input(&g.ty).named(&given_name(k)), |i, (knob, v)| i.field(knob, *v))
        }).collect();
        // The output giving the colour the next effect refines, and its type's name.
        let mut previous: Option<(pipeline::Output, String)> = None;
        for (k, effect) in self.effects.iter().enumerate() {
            let c = self.lib.node(&effect.node).ok_or(format!("no node `{}`", effect.node))?;
            let instance = s.add(self.lib.listing(&effect.node)?).named(&effect_id(k));
            effect.knobs.iter().for_each(|(n, v)| { instance.knob(n, *v); });
            let Some(out) = carried(&c) else {
                return Err(format!("`{}` gives no one output carrying an input", effect.node));
            };
            let refined = out.carries[0];
            let of_type = |ty: &str| {
                let at: Vec<usize> = (0..given.len()).filter(|&j| given[j].0.ty == ty).collect();
                match at[..] {
                    [j] => Ok(inputs[j].into()),
                    [] => Err(format!("`{}` needs a `{ty}`, which nothing given is", effect.node)),
                    _ => Err(format!("`{}` needs a `{ty}`, which several given values are", effect.node)),
                }
            };
            for input in &c.inputs {
                let ty = input.category_name();
                let from: pipeline::Output = if input.name == refined {
                    match &previous {
                        Some((end, was)) if *was == ty => end.clone(),
                        Some((_, was)) => {
                            return Err(format!("`{}` refines a `{ty}`, given a `{was}`", effect.node));
                        }
                        None if given.get(first).is_some_and(|g| g.0.ty == ty) => inputs[first].into(),
                        None => return Err(format!("`{}` refines a `{ty}`, given no such value", effect.node)),
                    }
                } else if input.ty == out.ty {
                    instance.read(input.role(), instance.out(out.role())).late();
                    continue;
                } else {
                    of_type(&ty)?
                };
                instance.read(input.role(), from);
            }
            previous = Some((instance.out(out.role()), out.category_name()));
        }
        let (end, _) = previous.expect("an effect");
        s.output(end).named(OUTPUT);
        s.built_in(&self.lib)
    }

    /// The knobs needing recompilation input node `input` of `pipeline` states, with their values.
    fn stated(&mut self, pipeline: &BuiltPipeline, input: &str) -> Result<Stated, String> {
        let spec = pipeline.inputs.iter().find(|i| i.name == input).ok_or(format!("the pipeline has no input node `{input}`"))?;
        if !self.types.iter().any(|t| t.0 == spec.ty) {
            self.types.push((spec.ty.clone(), mr_core::input::stored_type(&self.lib, &spec.ty)?));
        }
        let port = &self.types.iter().find(|t| t.0 == spec.ty).expect("just looked up").1;
        let all = mr_core::input::knobs(port, &spec.fields).into_iter();
        Ok(all.filter(|(k, _)| k.recompiles).map(|(k, v)| (k.knob.name.to_string(), v)).collect())
    }

    /// The chain run once on `outputs` (`pipeline`'s after a run) and `views` (the values of the
    /// inputs the pipeline drives, each holding every part of its type: the whole view), of
    /// which those [`feeding`] the output it refines ([`Chain::refines`]) are given: the last
    /// effect's output. Each is taken as the parts its effects read, those besides dropped where
    /// it enters ([`mr_core::input::narrowed`]). The pipeline is made at the first run and anew
    /// when the types given change or a knob needing recompilation of an input node of `pipeline`
    /// giving one (its histories then start again).
    pub fn run_once(&mut self, pipeline: &BuiltPipeline, outputs: &[Output], views: &[Given]) -> Result<Output, String> {
        let refined = self.refines(outputs)?;
        let fed = feeding(pipeline, &outputs[refined].name);
        let mut given: Vec<Given> = outputs
            .iter()
            .map(|o| (o.name.clone(), InputElement { ty: o.ty.clone(), parts: o.parts.clone() }, o.words.to_vec()))
            .collect();
        given.extend(views.iter().filter(|v| fed.contains(&v.0)).cloned());
        let mut types = vec![];
        for (k, g) in given.iter().enumerate() {
            // An output states nothing: only what an input node gives is given with its knobs.
            let stated = match k < outputs.len() {
                true => vec![],
                false => self.stated(pipeline, &g.0)?,
            };
            types.push((g.1.clone(), stated));
        }
        let made_for = (types, refined);
        if self.run.as_ref().is_none_or(|(was, _)| *was != made_for) {
            let pipeline = self.built(&made_for.0, refined)?;
            let compiled = CompiledPipeline::compile_with(&pipeline, &self.lib, Options::default())
                .map_err(|e| mr_core::compile::said(&e))?;
            self.run = Some((made_for, compiled));
        }
        let (_, compiled) = self.run.as_mut().expect("made above");
        let read: Vec<String> = compiled.inputs().into_iter().map(|(name, _)| name).collect();
        for (k, (_, element, words)) in given.into_iter().enumerate() {
            // An input no effect reads is dropped by compilation.
            if read.contains(&given_name(k)) {
                compiled.set_input(&given_name(k), &element, words)?;
            }
        }
        let made = compiled.next_values().map_err(|f| f.to_string())?;
        made.into_iter().find(|o| o.name == OUTPUT).ok_or(format!("the chain gave no `{OUTPUT}`"))
    }
}
