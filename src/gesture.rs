const EDGE: f32 = 0.10; // širina ivice (10% touchpada)
const STEP: f32 = 0.08; // pomak prsta za jedan korak

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

impl Edge {
    fn at(x: f32, y: f32) -> Option<Edge> {
        if x > 1.0 - EDGE {
            Some(Edge::Right)
        } else if x < EDGE {
            Some(Edge::Left)
        } else if y > 1.0 - EDGE {
            Some(Edge::Top)
        } else if y < EDGE {
            Some(Edge::Bottom)
        } else {
            None
        }
    }

    // Lijeva i desna ivica prate y, gornja i donja x
    fn along(self, x: f32, y: f32) -> f32 {
        match self {
            Edge::Left | Edge::Right => y,
            Edge::Top | Edge::Bottom => x,
        }
    }
}

struct Active {
    id: i32,
    edge: Option<Edge>,
    anchor: f32,
}

pub struct Recognizer {
    active: Option<Active>,
}

impl Recognizer {
    pub const fn new() -> Self {
        Recognizer { active: None }
    }

    /// finger = (id, x, y), ili None ako nema tačno jednog prsta
    pub fn update(&mut self, finger: Option<(i32, f32, f32)>) -> Option<(Edge, i32)> {
        let Some((id, x, y)) = finger else {
            // 0 koraka znači da je prst dignut s ivice
            let ended = self.active.take().and_then(|a| a.edge);
            return ended.map(|edge| (edge, 0));
        };

        match &mut self.active {
            Some(a) if a.id == id => {
                let edge = a.edge?;
                let steps = ((edge.along(x, y) - a.anchor) / STEP) as i32;
                if steps == 0 {
                    return None;
                }
                a.anchor += steps as f32 * STEP;
                Some((edge, steps))
            }
            _ => {
                // Ivica se određuje samo tamo gdje je dodir počeo
                let edge = Edge::at(x, y);
                let anchor = edge.map_or(0.0, |e| e.along(x, y));
                self.active = Some(Active { id, edge, anchor });
                None
            }
        }
    }

    /// Vraća true dok je prst aktivan na bilo kojoj ivici
    pub fn is_on_edge(&self) -> bool {
        self.active.as_ref().and_then(|a| a.edge).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn right_edge_up() {
        let mut r = Recognizer::new();
        assert_eq!(r.update(Some((1, 0.95, 0.50))), None);
        assert_eq!(r.update(Some((1, 0.95, 0.67))), Some((Edge::Right, 2)));
    }

    #[test]
    fn right_edge_down() {
        let mut r = Recognizer::new();
        r.update(Some((1, 0.95, 0.50)));
        assert_eq!(r.update(Some((1, 0.95, 0.41))), Some((Edge::Right, -1)));
    }

    #[test]
    fn starting_in_middle_does_nothing() {
        let mut r = Recognizer::new();
        r.update(Some((1, 0.50, 0.50)));
        assert_eq!(r.update(Some((1, 0.95, 0.90))), None);
    }
}