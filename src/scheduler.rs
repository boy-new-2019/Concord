//! In-memory scheduling. Only the UI thread admits, releases and advances jobs.
//! Workers publish newly assigned session IDs before any subsequent turn.
use crate::{model::*, runner::Control};
use anyhow::{Result, ensure};
use std::{
    collections::{HashMap, VecDeque},
    sync::{Arc, Mutex, atomic::Ordering},
};

type Pins = [String; 2];
pub fn overlap(a: &Pins, b: &Pins) -> bool {
    (0..2).any(|i| !a[i].is_empty() && a[i].eq_ignore_ascii_case(&b[i]))
}

#[derive(Clone, Default)]
pub struct Sessions(Arc<Mutex<HashMap<String, Pins>>>);
impl Sessions {
    fn occupied(&self, pins: &Pins) -> bool {
        self.0
            .lock()
            .unwrap()
            .values()
            .any(|other| overlap(pins, other))
    }
    pub fn claim(&self, j: &Job) -> Result<()> {
        let mut map = self.0.lock().unwrap();
        ensure!(
            !map.iter()
                .any(|(id, pins)| id != &j.id && overlap(&j.pins, pins)),
            "会话正被另一个任务使用，已停止继续投递"
        );
        if map.get(&j.id) != Some(&j.pins) {
            map.insert(j.id.clone(), j.pins.clone());
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct Scheduler {
    running: HashMap<String, Arc<Control>>,
    waiting: VecDeque<Job>,
    pub sessions: Sessions,
}
impl Scheduler {
    pub fn counts(&self) -> (usize, usize) {
        (self.running.len(), self.waiting.len())
    }
    pub fn active(&self, id: &str) -> bool {
        self.running.contains_key(id)
    }
    pub fn queued(&self, id: &str) -> bool {
        self.waiting.iter().any(|j| j.id == id)
    }
    pub fn check_new(&self, id: &str) -> Result<()> {
        ensure!(
            !self.active(id) && !self.queued(id),
            "该任务已在运行或排队，请勿重复提交"
        );
        Ok(())
    }
    pub fn blocked(&self, j: &Job) -> bool {
        self.sessions.occupied(&j.pins) || self.waiting.iter().any(|q| overlap(&j.pins, &q.pins))
    }
    pub fn enqueue(&mut self, j: Job) {
        self.waiting.push_back(j)
    }
    pub fn cancel_wait(&mut self, id: &str) -> Option<Job> {
        let index = self.waiting.iter().position(|j| j.id == id)?;
        self.waiting.remove(index)
    }
    // Allow independent jobs to bypass a blocked one, but never overtake an
    // earlier request for either of the same two conversations.
    pub fn next(&mut self) -> Option<Job> {
        let index = self.waiting.iter().enumerate().position(|(i, j)| {
            !self.sessions.occupied(&j.pins)
                && !self
                    .waiting
                    .iter()
                    .take(i)
                    .any(|earlier| overlap(&j.pins, &earlier.pins))
        })?;
        self.waiting.remove(index)
    }
    pub fn admit(&mut self, j: &Job) -> Result<Arc<Control>> {
        self.check_new(&j.id)?;
        self.sessions.claim(j)?;
        let ctl = Arc::new(Control::default());
        self.running.insert(j.id.clone(), ctl.clone());
        Ok(ctl)
    }
    pub fn release(&mut self, id: &str) -> Option<Pins> {
        self.running.remove(id)?;
        self.sessions.0.lock().unwrap().remove(id)
    }
    pub fn stop(&self, id: &str, pause: bool) -> bool {
        let Some(c) = self.running.get(id) else {
            return false;
        };
        if pause { &c.pause } else { &c.cancel }.store(true, Ordering::Release);
        true
    }
    pub fn stop_all(&mut self) {
        // Waiting jobs are already durable, paused checkpoints. They must
        // never start automatically on exit or after a crash.
        self.waiting.clear();
        for c in self.running.values() {
            c.cancel.store(true, Ordering::Release)
        }
    }
    pub fn hold_shared(&mut self, pins: &Pins) -> Vec<Job> {
        let mut held = Vec::new();
        let mut keep = VecDeque::new();
        for j in self.waiting.drain(..) {
            if overlap(&j.pins, pins) {
                held.push(j)
            } else {
                keep.push_back(j)
            }
        }
        self.waiting = keep;
        held
    }
}
