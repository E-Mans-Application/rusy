use std::collections::VecDeque;

use crate::{
    ast::{
        Ident,
        atomic::{AtomicExpr, AtomicFile, AtomicNode, Flow, Flows},
    },
    transforms::atomic::Atom,
};

impl Flow {
    pub fn is_pre_update(&self) -> bool {
        matches!(self.expr(), AtomicExpr::Pre(_, _))
    }
}

#[derive(Clone, Debug)]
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

        // Scheduling can be stuck because of cycles of "pre".
        // Those cycles are created because of how we treat dependencies of "pre" (see [`Graph::new`]).
        if scheduled.len() < self.len() {
            let remaining = in_degree
                .iter()
                .enumerate()
                .filter(|(_, d)| **d > 0)
                .map(|(i, _)| self[i].clone());
            for flow in Self::break_pre_cycle(remaining).schedule() {
                scheduled.insert(flow);
            }
        }

        scheduled
    }

    /// Breaks cycles of "pre" by introducing intermediary variables
    ///
    /// This transforms `x = pre y; y = pre x` into `tmp = pre y; x = tmp; y = pre x`, which can be scheduled.
    ///
    /// This only breaks the first cycle. If scheduling is still stuck you may need to call this again.
    fn break_pre_cycle<I>(mut iter: I) -> Flows
    where
        I: Iterator<Item = Flow>,
    {
        let mut flows = Flows::new();

        let flow = iter.next().expect("there's no cycle to break");
        // all "pre" have arity 1 after atomization
        assert_eq!(flow.lvalues().len(), 1, "causality violation");

        let (_, typ) = flow.lvalues()[0];

        let ident = Ident::fresh();
        flows.insert(Flow::new(
            vec![(ident, typ)],
            flow.expr().clone(),
            flow.clock(),
        ));
        flows.insert(Flow::new(
            flow.lvalues().to_vec(),
            Atom::Ident(ident).into(),
            flow.clock(),
        ));

        for flow in iter {
            flows.insert(flow);
        }

        flows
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
