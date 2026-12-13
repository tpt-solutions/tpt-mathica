use crate::normalize::shift;
use crate::term::RcTerm;

/// A typing context: a stack of term binders indexed by de Bruijn level from
/// the outside in. `lookup(0)` returns the most recently pushed type.
///
/// Invariant: every stored type's free variables are shifted so that they remain
/// valid one binder *deeper* than when the type was introduced. Pushing a new
/// binder therefore lifts every existing entry (and the new one) by one.
#[derive(Debug, Clone, Default)]
pub struct Context {
    pub types: Vec<RcTerm>,
}

impl Context {
    pub fn new() -> Context {
        Context { types: Vec::new() }
    }

    pub fn push(&mut self, ty: RcTerm) -> usize {
        // The new binder becomes the innermost, so every *existing* entry is now one
        // binder further out and its free variables must be lifted by one. The new
        // type `ty` is written in the current (pre-push) context, so it too must be
        // lifted by one to keep pointing at the same binders from inside the new
        // binder's scope.
        for t in &mut self.types {
            *t = shift(&*t, 1, 0);
        }
        self.types.push(shift(&ty, 1, 0));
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
