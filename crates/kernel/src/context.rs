use crate::term::RcTerm;

/// A typing context: a stack of term binders indexed by de Bruijn level from
/// the outside in. `lookup(0)` returns the most recently pushed type.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub types: Vec<RcTerm>,
}

impl Context {
    pub fn new() -> Context {
        Context { types: Vec::new() }
    }

    pub fn push(&mut self, ty: RcTerm) -> usize {
        self.types.push(ty);
        self.types.len() - 1
    }

    pub fn pop(&mut self) -> Option<RcTerm> {
        self.types.pop()
    }

    /// de Bruijn lookup: index 0 is the last pushed type.
    pub fn lookup(&self, index: u32) -> Option<&RcTerm> {
        let i = self.types.len().checked_sub(1)?.checked_sub(index as usize)?;
        self.types.get(i)
    }
}
