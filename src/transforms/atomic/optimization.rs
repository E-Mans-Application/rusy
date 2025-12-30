use crate::ast::{
    Ident,
    atomic::{AtomicFile, AtomicNode},
};

impl AtomicNode {
    fn remove_dead_code(&self) -> Self {
        let mut stack = vec![];
        let mut live = vec![false; self.flows().len()];

        for (output, _) in self.outputs() {
            stack.push(self.flows().get_key(Ident::variable(*output)));
        }

        for (index, flow) in self.flows().iter().enumerate() {
            if flow.has_side_effects() {
                stack.push(index);
            }
        }

        while let Some(key) = stack.pop() {
            if !live[key] {
                live[key] = true;
                for dep in self.flows()[key].dependencies() {
                    if self.flows().contains(dep) {
                        stack.push(self.flows().get_key(dep));
                    }
                }
            }
        }

        let flows = std::iter::zip(self.flows(), live)
            .filter_map(|(flow, live)| live.then_some(flow))
            .cloned()
            .collect();

        Self::new(
            self.name(),
            self.inputs().to_vec(),
            self.outputs().to_vec(),
            flows,
        )
    }
}

impl AtomicFile {
    pub(super) fn optimize(&self) -> Self {
        Self::new(
            self.nodes()
                .iter()
                .map(AtomicNode::remove_dead_code)
                .collect(),
        )
    }
}
