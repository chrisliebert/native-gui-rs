use std::cell::RefCell;
use std::rc::Rc;

type Listener<T> = Box<dyn Fn(&T)>;

/// A reactive signal that notifies listeners when its value changes.
pub struct Signal<T> {
    inner: Rc<RefCell<SignalInner<T>>>,
}

struct SignalInner<T> {
    value: T,
    listeners: Vec<Listener<T>>,
}

impl<T: Clone> Clone for Signal<T> {
    fn clone(&self) -> Self {
        Self {
            inner: Rc::clone(&self.inner),
        }
    }
}

impl<T: Clone + PartialEq> Signal<T> {
    /// Creates a new reactive signal with an initial value.
    pub fn new(initial: T) -> Self {
        Self {
            inner: Rc::new(RefCell::new(SignalInner {
                value: initial,
                listeners: Vec::new(),
            })),
        }
    }

    /// Gets the current value of the signal.
    pub fn get(&self) -> T {
        self.inner.borrow().value.clone()
    }

    /// Sets a new value for the signal, notifying listeners if the value changed.
    pub fn set(&self, new_value: T) {
        let mut inner = self.inner.borrow_mut();
        if inner.value != new_value {
            inner.value = new_value.clone();
            for listener in &inner.listeners {
                listener(&new_value);
            }
        }
    }

    /// Mutates the value in place and notifies listeners once if it changed.
    ///
    /// This is the main entry point for the observable store: views subscribe
    /// with [`Signal::subscribe`] and rebuild the affected widgets when the
    /// value they depend on changes.
    pub fn update(&self, mutate: impl FnOnce(&mut T)) {
        let mut inner = self.inner.borrow_mut();
        let mut candidate = inner.value.clone();
        mutate(&mut candidate);
        if inner.value != candidate {
            inner.value = candidate.clone();
            for listener in &inner.listeners {
                listener(&candidate);
            }
        }
    }

    /// Registers a callback to be invoked when the value changes.
    pub fn subscribe<F: Fn(&T) + 'static>(&self, callback: F) {
        self.inner.borrow_mut().listeners.push(Box::new(callback));
    }
}
