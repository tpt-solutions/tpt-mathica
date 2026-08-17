/// Universe levels. Small, ordered, with a least-upper-bound operation used
/// when forming dependent products.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Level(pub u32);

impl Level {
    pub const fn zero() -> Level {
        Level(0)
    }

    pub const fn succ(self) -> Level {
        Level(self.0 + 1)
    }

    pub const fn max(self, other: Level) -> Level {
        Level(if self.0 > other.0 { self.0 } else { other.0 })
    }
}

impl std::fmt::Display for Level {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Type {}", self.0)
    }
}
