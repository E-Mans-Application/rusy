use std::collections::VecDeque;

use crate::ast::atomic::{AtomicExpr, AtomicFile, AtomicNode, Flow, Flows};

impl Flow {
    fn is_pre_update(&self) -> bool {
        // FIXME(hack) - use IdentKind instead?
        matches!(self.expr(), AtomicExpr::Pre(_))
    }
}

struct Graph {
    dependencies: Vec<Vec<usize>>,
    dependents: Vec<Vec<usize>>,
}

impl Graph {
    pub fn new(flows: &Flows) -> Self {
        let mut this = Self {
            dependencies: vec![vec![]; flows.len()],
            dependents: vec![vec![]; flows.len()],
        };

        for (i, flow) in flows.iter().enumerate() {
            for dep in flow.dependencies() {
                if flows.contains(dep) {
                    let idx = flows.get_key(dep);

                    if flows[idx].is_pre_update() {
                        this.insert(idx, i);
                    } else {
                        this.insert(i, idx);
                    }
                }
            }
        }

        this
    }

    fn insert(&mut self, flow: usize, dependency: usize) {
        let deps = &mut self.dependencies[flow];
        if !deps.contains(&dependency) {
            deps.push(dependency);
        }

        let deps = &mut self.dependents[dependency];
        if !deps.contains(&flow) {
            deps.push(flow);
        }
    }
}

impl Flows {
    fn schedule(&self) -> Self {
        // TODO: group per clock for better locality/scoping in the generated code.

        let graph = Graph::new(self);
        let mut in_degree = graph.dependencies.iter().map(Vec::len).collect::<Vec<_>>();
        let Graph { dependents, .. } = graph;

        let mut queue = in_degree
            .iter()
            .enumerate()
            .filter_map(|(i, deg)| (*deg == 0).then_some(i))
            .collect::<VecDeque<_>>();

        let mut scheduled = Flows::new();
        while let Some(flow) = queue.pop_front() {
            scheduled.insert(self[flow].clone());
            for &dep in &dependents[flow] {
                in_degree[dep] -= 1;
                if in_degree[dep] == 0 {
                    queue.push_back(dep);
                }
            }
        }
        assert_eq!(scheduled.len(), self.len(), "causality violation");

        scheduled
    }
}

impl AtomicNode {
    fn schedule(&self) -> Self {
        Self::new(
            self.name(),
            self.inputs().to_vec(),
            self.outputs().to_vec(),
            self.flows().schedule(),
        )
    }
}

impl AtomicFile {
    pub(super) fn schedule(&self) -> Self {
        Self::new(self.nodes().iter().map(AtomicNode::schedule).collect())
    }
}
