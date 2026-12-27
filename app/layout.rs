#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Across,
    Down,
}
pub enum Node {
    Pane(u64),
    Split {
        axis: Axis,
        fraction: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

impl Node {
    pub fn split(&mut self, at: u64, id: u64, axis: Axis) {
        match self {
            Self::Pane(p) if *p == at => {
                *self = Self::Split {
                    axis,
                    fraction: 0.5,
                    first: Box::new(Self::Pane(at)),
                    second: Box::new(Self::Pane(id)),
                }
            }
            Self::Split { first, second, .. } => {
                first.split(at, id, axis);
                second.split(at, id, axis);
            }
            _ => (),
        }
    }

    pub fn remove(self, id: u64) -> Option<Self> {
        match self {
            Self::Pane(p) => (p != id).then_some(self),
            Self::Split {
                axis,
                fraction,
                first,
                second,
            } => match (first.remove(id), second.remove(id)) {
                (Some(a), Some(b)) => Some(Self::Split {
                    axis,
                    fraction,
                    first: Box::new(a),
                    second: Box::new(b),
                }),
                (a, b) => a.or(b),
            },
        }
    }

    pub fn ids(&self) -> Vec<u64> {
        match self {
            Self::Pane(p) => vec![*p],
            Self::Split { first, second, .. } => {
                let mut ids = first.ids();
                ids.extend(second.ids());
                ids
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_splits_preserve_order_and_collapse_on_close() {
        let mut root = Node::Pane(1);
        root.split(1, 2, Axis::Across);
        root.split(1, 3, Axis::Down);
        assert_eq!(root.ids(), [1, 3, 2]);
        let root = root.remove(1).unwrap();
        assert_eq!(root.ids(), [3, 2]);
        let root = root.remove(2).unwrap();
        assert_eq!(root.ids(), [3]);
        assert!(root.remove(3).is_none());
    }
}
