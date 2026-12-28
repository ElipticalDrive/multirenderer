//! What the known answers of nodes asking a held number ([`crate::held`]) share.

/// The known answer `of` asked with `value` at the input `port` of `node`.
pub(crate) fn asking(node: &mr_core::Node, mut of: mr_core::known::Known, port: &str, value: impl std::any::Any + Send + Sync + Clone) -> mr_core::known::Known {
    let at = node.inputs.iter().position(|i| i.name == port).unwrap_or_else(|| panic!("no input `{port}`"));
    of.runs.iter_mut().for_each(|run| run.inputs[at] = mr_core::known::given(value.clone()));
    of
}
