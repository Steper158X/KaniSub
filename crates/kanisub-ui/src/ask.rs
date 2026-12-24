//! Questions in the window that some work waits for the answer to.

use std::{
    cell::RefCell,
    pin::Pin,
    rc::Rc,
    task::{Context, Poll, Waker},
};

struct Slot<A> {
    answer: Option<A>,
    closed: bool,
    waiting: Option<Waker>,
}

struct Asked<A>(Rc<RefCell<Slot<A>>>);

impl<A> Drop for Asked<A> {
    fn drop(&mut self) {
        let mut slot = self.0.borrow_mut();
        slot.closed = true;
        let waiting = slot.waiting.take();
        drop(slot);
        waiting.into_iter().for_each(Waker::wake);
    }
}

/// Where a dialog puts the answer. Once all of these are gone, whoever
/// waits hears that there is none.
pub struct Answer<A>(Rc<Asked<A>>);

impl<A> Clone for Answer<A> {
    fn clone(&self) -> Self {
        Answer(self.0.clone())
    }
}

impl<A> PartialEq for Answer<A> {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

impl<A> Answer<A> {
    pub fn give(&self, answer: A) {
        let mut slot = self.0.0.borrow_mut();
        slot.answer = Some(answer);
        let waiting = slot.waiting.take();
        drop(slot);
        waiting.into_iter().for_each(Waker::wake);
    }
}

/// The answer to come; `None` when the dialog was closed without one.
pub struct Question<A>(Rc<RefCell<Slot<A>>>);

impl<A> Future for Question<A> {
    type Output = Option<A>;

    fn poll(self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Option<A>> {
        let mut slot = self.0.borrow_mut();
        if slot.answer.is_some() || slot.closed {
            return Poll::Ready(slot.answer.take());
        }
        slot.waiting = Some(context.waker().clone());
        Poll::Pending
    }
}

pub fn question<A>() -> (Answer<A>, Question<A>) {
    let slot = Rc::new(RefCell::new(Slot { answer: None, closed: false, waiting: None }));
    (Answer(Rc::new(Asked(slot.clone()))), Question(slot))
}
