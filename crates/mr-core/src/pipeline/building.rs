//! What a pipeline builds given other settings: whoever runs one keeps its [`Builder`] beside the
//! pipeline compiled, to run it again.
use std::sync::{Arc, Mutex, PoisonError};

use super::{Assembled, BuiltPipeline, Settings};
use crate::Library;

/// Runs a pipeline: what it builds given settings, ready to compile.
type Build = Box<dyn FnMut(&Settings) -> Result<Assembled, String> + Send>;

/// The values of the pipeline's own knobs a pipeline was built by, and the library assembled with
/// it.
type Last = (Vec<(&'static str, f64)>, Library);

/// A pipeline that can be run again: its pipeline depends on the settings given it alone
/// ([`Pipeline::given`](super::Pipeline::given)). Its clones are one.
#[derive(Clone)]
pub struct Builder {
    build: Arc<Mutex<Build>>,
    last: Arc<Mutex<Option<Last>>>,
}

impl Builder {
    /// Of the pipeline `build` runs.
    pub fn new(build: impl FnMut(&Settings) -> Result<Assembled, String> + Send + 'static) -> Builder {
        Builder { build: Arc::new(Mutex::new(Box::new(build))), last: Arc::default() }
    }

    /// What it builds given `settings`.
    pub fn build(&self, settings: &Settings) -> Result<Assembled, String> {
        let made = self.build.lock().unwrap_or_else(PoisonError::into_inner)(settings)?;
        *self.last.lock().unwrap_or_else(PoisonError::into_inner) = Some((made.pipeline.knobs.values(), made.library.clone()));
        Ok(made)
    }

    /// The library `pipeline`, one of its pipelines (however changed since), is compiled with: the
    /// nodes it defines are those of a run with the knobs that pipeline was built by.
    pub fn library(&self, pipeline: &BuiltPipeline) -> Result<Library, String> {
        let values = pipeline.knobs.values();
        let last = self.last.lock().unwrap_or_else(PoisonError::into_inner).clone();
        match last.filter(|l| l.0 == values) {
            Some((_, library)) => Ok(library),
            None => Ok(self.build(&Settings::building(&pipeline.knobs))?.library),
        }
    }
}
