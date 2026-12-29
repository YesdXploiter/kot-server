//! The server: the world under one lock and the thread where the bots live.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use crate::bots;
use crate::bots::orders::{next_rehearsal, obey};
use crate::clock;
use crate::control::draft::thaw;
use crate::designer;
use crate::journal::Journal;
use crate::store::Store;
use crate::world::World;

const SAVE_EVERY: f64 = 60.0;

pub struct Server {
    world: Mutex<World>,
    pub store: Store,
    pub journal: Journal,
    pub started: f64,
    /// Folders with the tables, the control panel page and what the owner has instead of them.
    pub content: PathBuf,
    pub panel: PathBuf,
    pub own: PathBuf,
    /// Grows when the world may have been changed.
    touched: AtomicU64,
    rehearsing: AtomicBool,
    designing: AtomicBool,
    stopping: AtomicBool,
}

impl Server {
    pub fn new(world: World, store: Store, journal: Journal, home: &Path, own: &Path) -> Arc<Server> {
        Arc::new(Server { world: Mutex::new(world), store, journal, started: clock::real(), content: home.join("content"),
                          panel: home.join("panel"), own: own.to_owned(), touched: AtomicU64::new(0), rehearsing: AtomicBool::new(false), designing: AtomicBool::new(false), stopping: AtomicBool::new(false) })
    }

    /// The world for one deed. The lock is still usable after a failure: `World::with` rolls back a botched deed by itself.
    pub fn world(&self) -> MutexGuard<'_, World> {
        self.touched.fetch_add(1, Ordering::Relaxed);
        self.look()
    }

    /// The world for reading only.
    pub fn look(&self) -> MutexGuard<'_, World> {
        self.world.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn touched(&self) -> u64 {
        self.touched.load(Ordering::Relaxed)
    }

    pub fn save(&self) -> io::Result<()> {
        self.store.save_all(&mut self.world())
    }

    pub fn stop(&self) {
        self.stopping.store(true, Ordering::Relaxed);
    }
    pub fn stopping(&self) -> bool {
        self.stopping.load(Ordering::Relaxed)
    }

    /// The bots live through the time up to the present. The lock is released after each deed so the game on the phone does not wait.
    pub fn catch_up(&self) {
        if self.world().closed_for().is_some() {
            return;
        }
        let until = clock::now();
        while !self.stopping() {
            // One bot's failure does not stop the others: its deed is rolled back, and the bot itself returns in an hour
            match catch_unwind(AssertUnwindSafe(|| bots::advance(&mut self.world(), until))) {
                Ok(true) => {}
                Ok(false) => break,
                Err(_) => bots::plan_lost(&mut self.world(), until + clock::HOUR),
            }
        }
    }

    /// The bots' life: once a second it catches up with the present.
    pub fn live(self: &Arc<Server>) {
        let mut saved = clock::real();
        for second in 0_u64.. {
            if self.stopping() {
                break;
            }
            thread::sleep(Duration::from_secs(1));
            self.catch_up();
            obey(&mut self.world());
            thaw(&mut self.world());
            self.rehearse();
            if second % 10 == 0 || designer::is_ordered(&self.look()) {
                self.design(); // comparing all bots with each other is not instant
            }
            if clock::real() - saved >= SAVE_EVERY {
                saved = clock::real();
                if let Err(error) = self.save() {
                    println!("not saved: {error}");
                }
            }
        }
    }

    /// Makes sure every person has thief runs ready for their current dungeon. Computes one batch at a time.
    fn rehearse(self: &Arc<Server>) {
        self.beside(|server| &server.rehearsing, |server| next_rehearsal(&mut server.world()), |server, task| {
            let runs = task.play();
            task.finish(&mut server.world(), runs);
        });
    }

    /// Finds trap layouts: those ordered in the control panel and for the bots.
    fn design(self: &Arc<Server>) {
        self.beside(|server| &server.designing, |server| designer::next(&server.look()), |server, work| {
            let hurry = || work.is_spare() && designer::is_ordered(&server.look()); // an order from the control panel must not wait
            let found = work.run(|| server.stopping() || hurry());
            if found.is_some() || !hurry() {
                work.finish(&mut server.world(), found);
            }
        });
    }

    /// A long computation in its own thread while the game goes on: one job at a time.
    fn beside<T: Send + 'static>(self: &Arc<Server>, busy: fn(&Server) -> &AtomicBool, next: fn(&Server) -> Option<T>, work: fn(&Server, T)) {
        if busy(self).load(Ordering::Relaxed) {
            return;
        }
        let Some(task) = next(self) else { return };
        busy(self).store(true, Ordering::Relaxed);
        let server = self.clone();
        thread::spawn(move || {
            if catch_unwind(AssertUnwindSafe(|| work(&server, task))).is_err() {
                thread::sleep(Duration::from_secs(600)); // such a dungeon cannot be played: don't retry too often
            }
            busy(&server).store(false, Ordering::Relaxed);
        });
    }
}
