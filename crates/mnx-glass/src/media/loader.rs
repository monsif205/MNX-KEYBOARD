// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
//! Background decoder: one worker thread takes jobs, decodes, and sends the
//! pixels back, so the UI thread never stalls on a large photo.

use crate::media::decode::{self, Pixels};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::thread;

pub enum Source {
    Path(String),
    /// Encoded JPEG / PNG / WebP bytes.
    Bytes(Vec<u8>),
    /// Raw RGBA8 pixels.
    Rgba(u32, u32, Vec<u8>),
    /// Pixels produced on the worker thread (procedural content): (w, h, rgba).
    Generate(Box<dyn FnOnce() -> (u32, u32, Vec<u8>) + Send>),
}

pub enum Job {
    Thumb { key: u64, src: Source, side: u32 },
    Full { key: u64, src: Source, max: u32 },
}

pub struct Done {
    pub key: u64,
    pub full: bool,
    pub pixels: Option<Pixels>,
}

pub struct Loader {
    jobs: Sender<Job>,
    done: Receiver<Done>,
}

impl Default for Loader {
    fn default() -> Self {
        let (jobs, rx) = channel::<Job>();
        let (tx, done) = channel::<Done>();
        let spawned = thread::Builder::new().name("mnx-decode".into()).spawn(move || {
            for job in rx {
                let out = match job {
                    Job::Thumb { key, src, side } => Done { key, full: false, pixels: read(src).and_then(|b| decode::thumbnail(b, side)) },
                    Job::Full { key, src, max } => Done { key, full: true, pixels: read(src).and_then(|b| decode::fit(b, max)) },
                };
                if tx.send(out).is_err() {
                    break;
                }
            }
        });
        if let Err(e) = spawned {
            log::error!("decoder thread: {e}");
        }
        Self { jobs, done }
    }
}

fn read(src: Source) -> Option<decode::Input> {
    match src {
        Source::Bytes(b) => Some(decode::Input::Encoded(b)),
        Source::Rgba(w, h, px) => Some(decode::Input::Raw(w, h, px)),
        Source::Generate(f) => {
            let (w, h, px) = f();
            Some(decode::Input::Raw(w, h, px))
        }
        Source::Path(p) => std::fs::read(&p).map_err(|e| log::warn!("read {p}: {e}")).ok().map(decode::Input::Encoded),
    }
}

impl Loader {
    pub fn submit(&self, job: Job) {
        let _ = self.jobs.send(job);
    }

    /// Results finished since the last call.
    pub fn poll(&self) -> impl Iterator<Item = Done> + '_ {
        self.done.try_iter()
    }
}
