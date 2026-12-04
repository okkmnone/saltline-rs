//! Typed single-threaded event queues for native GameObject behaviours.
//! Events belong to the world, not an ECS scheduler, transport, or scripting VM.
use std::any::Any;

/// One frame-ordered stream of native events of the same Rust type.
pub struct EventQueue<E> {
    pending: Vec<E>,
}
impl<E> Default for EventQueue<E> {
    fn default() -> Self {
        Self {
            pending: Vec::new(),
        }
    }
}
impl<E> EventQueue<E> {
    pub fn push(&mut self, event: E) {
        self.pending.push(event);
    }
    pub fn drain(&mut self) -> Vec<E> {
        std::mem::take(&mut self.pending)
    }
    pub fn len(&self) -> usize {
        self.pending.len()
    }
    pub fn is_empty(&self) -> bool {
        self.pending.is_empty()
    }
    pub fn clear(&mut self) {
        self.pending.clear();
    }
}
impl super::hierarchy::ObjectWorld {
    /// Register an event stream before native behaviours emit to it.
    /// Calling this repeatedly preserves pending events.
    pub fn register_events<T: Any>(&mut self) {
        if self.get_resource::<EventQueue<T>>().is_none() {
            self.insert_resource(EventQueue::<T>::default());
        }
    }
    /// Take one event stream in emission order, leaving it empty.
    pub fn drain_events<T: Any>(&mut self) -> Vec<T> {
        self.get_resource_mut::<EventQueue<T>>()
            .map_or_else(Vec::new, EventQueue::drain)
    }
}
