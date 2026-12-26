//! Work on many files: download, upload, copy, move, delete. Nothing is replaced unless asked,
//! nothing is removed before its copy is complete, and a job says what happened to every file.

use super::{At, Listing, Sent, Show, StorageApi, Target};
use bytes::Bytes;
use cloud_core::storage::checksum::Crc32c;
use cloud_core::storage::{Object, kind};
use cloud_core::{CloudError, ErrorKind};
use futures::StreamExt as _;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};
use tokio::io::{AsyncReadExt as _, AsyncSeekExt as _};

/// Files at the same time.
const SIDE_BY_SIDE: usize = 6;
/// Google asks for a multiple of 256 KB.
const PART: usize = 8 * 1024 * 1024;
const ATTEMPTS: u32 = 5;
/// A connection that sends nothing for so long is taken as lost.
const SILENCE: Duration = Duration::from_secs(60);

#[derive(Debug, Clone)]
pub enum Work {
    Download {
        at: At,
        object: Object,
        to: PathBuf,
        /// The file or folder on this Mac that it may take the place of.
        over: Option<Here>,
    },
    Upload {
        at: At,
        from: PathBuf,
        size: u64,
        name: String,
        /// The live file that it may take the place of.
        over: Option<u64>,
    },
    Copy {
        at: At,
        object: Object,
        to: Target,
        /// Then removes the original.
        and_remove: bool,
    },
    /// The second half of a move whose original could not be removed.
    Finish {
        at: At,
        object: Object,
        /// Where the copy was made.
        to: Target,
    },
    Delete {
        at: At,
        object: Object,
    },
    Restore {
        at: At,
        object: Object,
        /// The live file that it may take the place of.
        over: Option<u64>,
    },
}

/// What has a name on this Mac.
#[derive(Debug, Clone, PartialEq)]
pub struct Here {
    pub folder: bool,
    pub size: u64,
    pub changed: Option<SystemTime>,
}

impl Here {
    pub fn at(path: &Path) -> Option<Self> {
        let known = std::fs::metadata(path).ok()?;
        Some(Self {
            folder: known.is_dir(),
            size: known.len(),
            changed: known.modified().ok(),
        })
    }
}

impl Work {
    pub fn name(&self) -> &str {
        match self {
            Work::Upload { name, .. } => name,
            Work::Download { object, .. }
            | Work::Copy { object, .. }
            | Work::Finish { object, .. }
            | Work::Delete { object, .. }
            | Work::Restore { object, .. } => &object.name,
        }
    }

    /// Where it ends up, for a question about a name that exists.
    pub fn goes_to(&self) -> String {
        match self {
            Work::Download { to, .. } => to.display().to_string(),
            Work::Upload { at, name, .. } => format!("gs://{}/{name}", at.bucket),
            Work::Copy { to, .. } => format!("gs://{}/{}", to.bucket, to.name),
            Work::Finish { at, object, .. } | Work::Delete { at, object } | Work::Restore { at, object, .. } => {
                format!("gs://{}/{}", at.bucket, object.name)
            }
        }
    }

    /// The bucket whose file goes when it is replaced. None for files on this Mac.
    pub fn into_bucket(&self) -> Option<&str> {
        match self {
            Work::Download { .. } => None,
            Work::Copy { to, .. } => Some(&to.bucket),
            Work::Upload { at, .. } | Work::Finish { at, .. } | Work::Delete { at, .. } | Work::Restore { at, .. } => {
                Some(&at.bucket)
            }
        }
    }

    /// The file on this Mac that it writes.
    pub fn on_this_mac(&self) -> Option<&Path> {
        match self {
            Work::Download { to, .. } => Some(to),
            _ => None,
        }
    }

    /// The file in a bucket that it is about.
    pub fn object(&self) -> Option<&Object> {
        match self {
            Work::Upload { .. } => None,
            Work::Download { object, .. }
            | Work::Copy { object, .. }
            | Work::Finish { object, .. }
            | Work::Delete { object, .. }
            | Work::Restore { object, .. } => Some(object),
        }
    }

    /// The live file that it may take the place of.
    fn over(&self) -> Option<u64> {
        match self {
            Work::Copy { to, .. } => to.over,
            Work::Upload { over, .. } | Work::Restore { over, .. } => *over,
            Work::Download { .. } | Work::Finish { .. } | Work::Delete { .. } => None,
        }
    }

    /// Whether it may take the place of one certain file.
    fn may_replace(&self) -> bool {
        self.over().is_some() || matches!(self, Work::Download { over: Some(_), .. })
    }

    /// What is there now, under the name that it wants.
    async fn there(&self, api: &dyn StorageApi) -> Result<Option<Object>, CloudError> {
        let found = match self {
            Work::Download { .. } => return Ok(None),
            Work::Upload { at, name, .. } => api.object(at, name, None).await,
            Work::Copy { at, to, .. } => api.object(&at.other(&to.bucket), &to.name, None).await,
            Work::Finish { at, object, .. } | Work::Delete { at, object } | Work::Restore { at, object, .. } => {
                api.object(at, &object.name, None).await
            }
        };
        match found {
            Ok(o) => Ok(Some(o)),
            Err(e) if e.kind == ErrorKind::NotFound => Ok(None),
            Err(e) if e.is_login() || e.kind == ErrorKind::Offline => Err(e),
            Err(e) => Err(CloudError::new(
                ErrorKind::Conflict,
                format!(
                    "The name exists already, and what is there could not be looked at. {}. {}",
                    e.title(),
                    e.explanation()
                ),
            )),
        }
    }

    pub fn size(&self) -> u64 {
        match self {
            Work::Download { object, .. } | Work::Copy { object, .. } => object.size,
            Work::Upload { size, .. } => *size,
            Work::Finish { .. } | Work::Delete { .. } | Work::Restore { .. } => 0,
        }
    }
}

/// Left alone, because the name exists.
#[derive(Debug, Clone)]
pub struct Existing {
    pub work: Work,
    /// The file that has the name. None for files on this Mac.
    pub there: Option<Object>,
    /// What has the name on this Mac. None in a bucket.
    pub here: Option<Here>,
    /// It is another file than the one that was to be replaced.
    pub changed: bool,
}

impl Existing {
    /// The same work, allowed to take the place of exactly the file that was found.
    pub fn replacing(self) -> Work {
        let found = self.there.map(|o| o.generation);
        let mut work = self.work;
        match &mut work {
            Work::Copy { to, .. } => to.over = found,
            Work::Upload { over, .. } | Work::Restore { over, .. } => *over = found,
            Work::Download { over, .. } => *over = self.here,
            Work::Finish { .. } | Work::Delete { .. } => {}
        }
        work
    }
}

/// What happened, also while the job runs and after it was stopped.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub done: usize,
    /// Of files that an earlier try copied, and that are moved whole now.
    pub copied_before: u64,
    pub failed: Vec<(Work, CloudError)>,
    pub existing: Vec<Existing>,
    /// The live files that were deleted, so that exactly these can come back.
    pub removed: Vec<(At, Object)>,
}

/// Read by the interface while the job runs.
#[derive(Default)]
pub struct Meter {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
    pub files_done: AtomicU64,
    pub bytes_done: AtomicU64,
    /// No other file is begun while this is set.
    pub held: AtomicBool,
    report: Mutex<Report>,
}

impl Meter {
    pub fn report(&self) -> Report {
        self.report.lock().unwrap().clone()
    }

    pub fn expect(&self, work: &[Work]) {
        self.files.store(work.len() as u64, Relaxed);
        self.bytes.store(work.iter().map(Work::size).sum(), Relaxed);
    }
}

/// Counts the bytes of one file, and takes them back when it has to start again.
struct Count<'a> {
    meter: &'a Meter,
    counted: AtomicU64,
}

impl Count<'_> {
    fn set(&self, now: u64) {
        let before = self.counted.swap(now, Relaxed);
        self.meter.bytes_done.fetch_add(now.wrapping_sub(before), Relaxed);
    }
}

/// How one piece of work ended.
enum End {
    Done,
    /// The name exists, or is another file than the one that may be replaced.
    Taken,
    /// The copy is there, and the original could not be removed.
    Left(CloudError),
    /// The copy that was made is not there any more. The original is the only one, so it stays.
    Lost,
}

impl End {
    fn new(written: bool) -> Self {
        if written { End::Done } else { End::Taken }
    }
}

/// Does all the work. `replace` allows it to write over files on this Mac. In a bucket only the
/// file goes that the work itself names.
pub async fn run(
    api: Arc<dyn StorageApi>,
    work: Vec<Work>,
    replace: bool,
    meter: Arc<Meter>,
) -> Result<(), CloudError> {
    meter.expect(&work);
    // After a lost login or connection, the rest would only fail slowly.
    let stop: Mutex<Option<CloudError>> = Mutex::new(None);
    let stopped = AtomicBool::new(false);
    let (api, meter, stop, stopped) = (&api, &meter, &stop, &stopped);
    futures::stream::iter(work)
        .for_each_concurrent(SIDE_BY_SIDE, |w| async move {
            while meter.held.load(Relaxed) {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            if stopped.load(Relaxed) {
                let error = stop.lock().unwrap().clone();
                let error = error.unwrap_or_else(|| CloudError::unexpected("Not tried"));
                meter.report.lock().unwrap().failed.push((w, error));
                return;
            }
            let count = Count {
                meter,
                counted: AtomicU64::new(0),
            };
            let result = one(api.as_ref(), &w, replace, &count).await;
            let (w, e) = match result {
                Ok(End::Done) => {
                    count.set(w.size());
                    let mut report = meter.report.lock().unwrap();
                    report.done += 1;
                    if let Work::Finish { object, .. } = &w {
                        report.copied_before += object.size;
                    }
                    if let Work::Delete { at, object } = w
                        && object.is_live()
                    {
                        report.removed.push((at, object));
                    }
                    meter.files_done.fetch_add(1, Relaxed);
                    return;
                }
                Ok(End::Taken) => match w.there(api.as_ref()).await {
                    Ok(there) => {
                        count.set(0);
                        let changed = w.may_replace();
                        let here = w.on_this_mac().and_then(Here::at);
                        let mut report = meter.report.lock().unwrap();
                        report.existing.push(Existing {
                            work: w,
                            there,
                            here,
                            changed,
                        });
                        return;
                    }
                    Err(e) => (w, e),
                },
                // Only the second half is left to do.
                Ok(End::Left(e)) => match w {
                    Work::Copy { at, object, to, .. } => (Work::Finish { at, object, to }, e),
                    other => (other, e),
                },
                // Then the whole move is left to do.
                Ok(End::Lost) => {
                    let e = CloudError::invalid("The copy is no longer there, so this file was kept.");
                    match w {
                        Work::Finish { at, object, mut to } => {
                            // Nothing that has the name now may be replaced for it.
                            to.over = None;
                            let again = Work::Copy {
                                at,
                                object,
                                to,
                                and_remove: true,
                            };
                            (again, e)
                        }
                        other => (other, e),
                    }
                }
                Err(e) => (w, e),
            };
            count.set(0);
            if e.is_login() || e.kind == ErrorKind::Offline {
                *stop.lock().unwrap() = Some(e.clone());
                stopped.store(true, Relaxed);
            }
            meter.report.lock().unwrap().failed.push((w, e));
        })
        .await;
    Ok(())
}

async fn one(api: &dyn StorageApi, work: &Work, replace: bool, count: &Count<'_>) -> Result<End, CloudError> {
    match work {
        Work::Download { at, object, to, over } => match download(api, at, object, to, (replace, over), count).await {
            Err(e) if e.kind == ErrorKind::NotFound => Err(why_gone(api, at, object, None, e).await),
            other => other.map(End::new),
        },
        Work::Upload {
            at,
            from,
            size,
            name,
            over,
        } => upload(api, at, (from, *size), name, *over, count).await.map(End::new),
        Work::Copy {
            at,
            object,
            to,
            and_remove,
        } => {
            let in_place = at.bucket == to.bucket && object.name == to.name;
            match copy(api, at, object, to, count).await {
                Ok(true) => {}
                Ok(false) if in_place => {
                    return Err(CloudError::new(
                        ErrorKind::Conflict,
                        "The file changed meanwhile, so it was left as it was.",
                    ));
                }
                Ok(false) => return Ok(End::Taken),
                Err(e) if e.kind == ErrorKind::NotFound => {
                    return Err(why_gone(api, at, object, Some(&to.bucket), e).await);
                }
                Err(e) => return Err(e),
            }
            if !*and_remove {
                return Ok(End::Done);
            }
            Ok(remove_original(api, at, object).await)
        }
        // Since the copy was made, somebody may have deleted it or written something else there.
        Work::Finish { at, object, to } => match holds_copy(api, at, object, to).await? {
            true => Ok(remove_original(api, at, object).await),
            false => Ok(End::Lost),
        },
        Work::Delete { at, object } => {
            let live = object.is_live();
            match api.delete(at, &object.name, object.generation, live).await {
                Ok(()) => Ok(End::Done),
                Err(e) if e.kind == ErrorKind::Conflict => Err(CloudError::new(
                    ErrorKind::Conflict,
                    "It changed after it was counted, so it was kept.",
                )),
                Err(e) if e.kind == ErrorKind::NotFound => Err(why_gone(api, at, object, None, e).await),
                Err(e) => Err(e),
            }
        }
        Work::Restore { at, object, over } => {
            let back = match object.soft_delete_time.is_empty() {
                false => exists(api.restore(at, &object.name, object.generation, *over).await),
                // An older version comes back as a copy on top of the live one.
                true => {
                    let to = Target {
                        bucket: at.bucket.clone(),
                        name: object.name.clone(),
                        class: None,
                        over: *over,
                    };
                    copy(api, at, object, &to, count).await
                }
            };
            back.map(End::new)
        }
    }
}

/// Only the version that was copied goes. One that was written meanwhile stays.
async fn remove_original(api: &dyn StorageApi, at: &At, o: &Object) -> End {
    match api.delete(at, &o.name, o.generation, true).await {
        Ok(()) => End::Done,
        Err(e) if e.kind == ErrorKind::NotFound => End::Done,
        Err(e) if e.kind == ErrorKind::Conflict => End::Left(CloudError::new(
            ErrorKind::Conflict,
            "It was copied, but the original changed meanwhile and was kept.",
        )),
        Err(e) => End::Left(e),
    }
}

/// "Not found" is said about the file, and also about the bucket it should go to. Looks which it is.
async fn why_gone(api: &dyn StorageApi, at: &At, o: &Object, into: Option<&str>, e: CloudError) -> CloudError {
    let conflict = |text: &str| CloudError::new(ErrorKind::Conflict, text);
    let version = (!o.is_live()).then_some(o.generation);
    match (api.object(at, &o.name, version).await, into) {
        (Ok(now), _) if now.generation != o.generation => {
            conflict("It changed after it was counted, so it was left as it was.")
        }
        (Ok(_), Some(bucket)) => conflict(&format!("There is no bucket named {bucket}.")),
        (Err(now), _) if now.kind == ErrorKind::NotFound => {
            conflict("It is no longer there: somebody deleted or renamed it.")
        }
        _ => e,
    }
}

/// A refused condition on "must be new" says that the name exists.
fn exists<T>(result: Result<T, CloudError>) -> Result<bool, CloudError> {
    match result {
        Ok(_) => Ok(true),
        Err(e) if e.kind == ErrorKind::Conflict => Ok(false),
        Err(e) => Err(e),
    }
}

async fn copy(api: &dyn StorageApi, at: &At, o: &Object, to: &Target, count: &Count<'_>) -> Result<bool, CloudError> {
    let mut token: Option<String> = None;
    let mut attempt = 1;
    loop {
        match api.rewrite(at, o, to, token.as_deref()).await {
            Ok(step) => {
                count.set(step.written);
                match step.token {
                    Some(t) => token = Some(t),
                    None => return Ok(true),
                }
                attempt = 1;
            }
            // After a lost answer, the copy that exists may be our own.
            Err(e) if e.kind == ErrorKind::Conflict && attempt > 1 && same_as(api, at, o, to).await => {
                return Ok(true);
            }
            Err(e) if e.kind == ErrorKind::Conflict => return Ok(false),
            Err(e) if worth_repeating(&e) && attempt < ATTEMPTS => {
                tokio::time::sleep(api.pause(attempt)).await;
                attempt += 1;
            }
            Err(e) => return Err(e),
        }
    }
}

async fn same_as(api: &dyn StorageApi, at: &At, o: &Object, to: &Target) -> bool {
    holds_copy(api, at, o, to).await.unwrap_or(false)
}

/// Whether the file at `to` has the same content as `o`. Fails when it can't be looked at.
async fn holds_copy(api: &dyn StorageApi, at: &At, o: &Object, to: &Target) -> Result<bool, CloudError> {
    let class = |f: &Object| to.class.as_ref().is_none_or(|c| *c == f.storage_class);
    match api.object(&at.other(&to.bucket), &to.name, None).await {
        Ok(f) => Ok(f.size == o.size && f.crc32c == o.crc32c && !f.crc32c.is_empty() && class(&f)),
        Err(e) if e.kind == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

fn worth_repeating(e: &CloudError) -> bool {
    matches!(
        e.kind,
        ErrorKind::Offline | ErrorKind::Timeout | ErrorKind::Server { .. } | ErrorKind::Quota { .. }
    )
}

fn disk(e: &std::io::Error) -> CloudError {
    CloudError::invalid(match e.kind() {
        std::io::ErrorKind::StorageFull => "The disk of this Mac is full.".to_string(),
        std::io::ErrorKind::PermissionDenied => "This Mac does not allow it here.".to_string(),
        std::io::ErrorKind::NotFound => "The file is no longer on this Mac.".to_string(),
        std::io::ErrorKind::IsADirectory => "A folder on this Mac has this name. It was kept.".to_string(),
        std::io::ErrorKind::NotADirectory => {
            "A file on this Mac has the name of the folder it should go into.".to_string()
        }
        _ => format!("This Mac says: {e}"),
    })
}

/// A file that has no name yet. It goes away unless it is kept.
struct Unfinished(Option<PathBuf>);

impl Unfinished {
    fn beside(to: &Path) -> std::io::Result<(Self, std::fs::File)> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        if let Some(folder) = to.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let n = NEXT.fetch_add(1, Relaxed);
        let path = to.with_file_name(format!(".gcloud-ui-{}-{n}.part", std::process::id()));
        let file = std::fs::File::create_new(&path)?;
        Ok((Self(Some(path)), file))
    }

    fn path(&self) -> &Path {
        self.0.as_deref().expect("not kept yet")
    }

    /// Gives it its name. False when that name exists and must stay.
    fn keep(mut self, to: &Path, replace: bool) -> std::io::Result<bool> {
        let path = self.path().to_path_buf();
        if replace {
            std::fs::rename(&path, to)?;
            self.0 = None;
            return Ok(true);
        }
        match std::fs::hard_link(&path, to) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => Ok(false),
            // Some disks have no hard links.
            Err(_) if to.exists() => Ok(false),
            Err(_) => {
                std::fs::rename(&path, to)?;
                self.0 = None;
                Ok(true)
            }
        }
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if let Some(path) = &self.0 {
            std::fs::remove_file(path).ok();
        }
    }
}

async fn download(
    api: &dyn StorageApi,
    at: &At,
    o: &Object,
    to: &Path,
    (replace, over): (bool, &Option<Here>),
    count: &Count<'_>,
) -> Result<bool, CloudError> {
    if o.is_folder_marker() {
        std::fs::create_dir_all(to).map_err(|e| disk(&e))?;
        return Ok(true);
    }
    // Every name, only a free one, or also the one file that was asked about.
    let over = over.clone();
    let may = move |to: &Path| replace || Here::at(to).is_none_or(|h| over.as_ref() == Some(&h));
    if !may(to) {
        return Ok(false);
    }
    let (part, mut file) = Unfinished::beside(to).map_err(|e| disk(&e))?;
    let mut sum = Crc32c::default();
    let (mut have, mut attempt) = (0u64, 1);
    while have < o.size || (o.size == 0 && attempt == 1) {
        let before = have;
        let result = pour(api, at, o, &mut file, &mut sum, &mut have, count).await;
        // Something arrived, so the connection works in between.
        if have > before {
            attempt = 1;
        }
        match result {
            Ok(()) if have >= o.size => break,
            Ok(()) if attempt < ATTEMPTS => {}
            Err(e) if worth_repeating(&e) && attempt < ATTEMPTS => {}
            Ok(()) => return Err(CloudError::new(ErrorKind::Offline, "The file ended early.")),
            Err(e) => return Err(e),
        }
        tokio::time::sleep(api.pause(attempt)).await;
        attempt += 1;
    }
    if !o.crc32c.is_empty() && sum.text() != o.crc32c {
        return Err(CloudError::unexpected(
            "The file arrived damaged: its checksum is another one. Nothing was saved.",
        ));
    }
    file.sync_all().map_err(|e| disk(&e))?;
    let (o, to) = (o.clone(), to.to_path_buf());
    let done = tokio::task::spawn_blocking(move || {
        // It took a while. A free name may be taken by now, which `keep` notices by itself.
        let replace = replace || to.exists();
        if replace && !may(&to) {
            return Ok(false);
        }
        if o.content_encoding == "gzip" && !kind::content_type(&o.name).contains("gzip") {
            // Kept packed at Google, meant to be read unpacked.
            let packed = std::fs::File::open(part.path())?;
            let (plain, mut out) = Unfinished::beside(&to)?;
            std::io::copy(&mut flate2::read::MultiGzDecoder::new(packed), &mut out)?;
            return plain.keep(&to, replace);
        }
        part.keep(&to, replace)
    });
    let done = done.await.map_err(|e| CloudError::unexpected(e.to_string()))?;
    done.map_err(|e| disk(&e))
}

async fn pour(
    api: &dyn StorageApi,
    at: &At,
    o: &Object,
    file: &mut std::fs::File,
    sum: &mut Crc32c,
    have: &mut u64,
    count: &Count<'_>,
) -> Result<(), CloudError> {
    let mut stream = api.read(at, o, *have, None).await?;
    loop {
        let next = tokio::time::timeout(SILENCE, stream.next()).await;
        let Some(bytes) = next.map_err(|_| CloudError::new(ErrorKind::Timeout, "Nothing arrived for a minute."))?
        else {
            return Ok(());
        };
        let bytes = bytes?;
        file.write_all(&bytes).map_err(|e| disk(&e))?;
        sum.add(&bytes);
        *have += bytes.len() as u64;
        count.set(*have);
    }
}

async fn upload(
    api: &dyn StorageApi,
    at: &At,
    (from, size): (&Path, u64),
    name: &str,
    over: Option<u64>,
    count: &Count<'_>,
) -> Result<bool, CloudError> {
    let mut file = tokio::fs::File::open(from).await.map_err(|e| disk(&e))?;
    let changed = || CloudError::invalid("The file changed while it was being uploaded. Try it again.");
    if file.metadata().await.map_err(|e| disk(&e))?.len() != size {
        return Err(changed());
    }
    let kind = kind::content_type(name);
    let start = || api.start_upload(at, name, kind, size, over);
    let mut session = match start().await {
        Err(e) if e.kind == ErrorKind::Conflict => return Ok(false),
        other => other?,
    };
    let (mut sent, mut attempt) = (0u64, 1);
    let object = loop {
        count.set(sent);
        file.seek(std::io::SeekFrom::Start(sent)).await.map_err(|e| disk(&e))?;
        let mut part = vec![0; PART.min((size - sent) as usize)];
        file.read_exact(&mut part).await.map_err(|_| changed())?;
        let mut answer = api.send_part(&session, sent, size, Bytes::from(part)).await;
        if let Err(e) = &answer
            && worth_repeating(e)
            && attempt < ATTEMPTS
        {
            tokio::time::sleep(api.pause(attempt)).await;
            attempt += 1;
            answer = match api.arrived(&session, size).await {
                Err(e) if worth_repeating(&e) => Ok(Sent::Part(sent)),
                other => other,
            };
        }
        match answer {
            Ok(Sent::All(o)) => break o,
            Ok(Sent::Part(now)) if now > size => return Err(CloudError::unexpected("The server counted too much.")),
            Ok(Sent::Part(now)) => {
                if now > sent {
                    attempt = 1;
                } else if attempt >= ATTEMPTS {
                    api.give_up(&session).await;
                    return Err(CloudError::new(ErrorKind::Offline, "The upload did not get further."));
                } else {
                    attempt += 1;
                }
                sent = now;
            }
            // Another file with this name arrived first.
            Err(e) if e.kind == ErrorKind::Conflict => return Ok(false),
            // Google forgot the session.
            Err(e) if e.kind == ErrorKind::NotFound && attempt < ATTEMPTS => {
                attempt += 1;
                sent = 0;
                session = start().await?;
            }
            Err(e) => {
                api.give_up(&session).await;
                return Err(e);
            }
        }
    };
    let path = from.to_path_buf();
    let sum = tokio::task::spawn_blocking(move || checksum(&path)).await;
    let sum = sum
        .map_err(|e| CloudError::unexpected(e.to_string()))?
        .map_err(|e| disk(&e))?;
    if !object.crc32c.is_empty() && sum != object.crc32c {
        return Err(CloudError::unexpected(
            "What arrived is not what is on this Mac: the file may have changed meanwhile. Upload it again.",
        ));
    }
    Ok(true)
}

fn checksum(path: &Path) -> std::io::Result<String> {
    let mut file = std::fs::File::open(path)?;
    let mut sum = Crc32c::default();
    let mut buffer = vec![0; 1 << 20];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(sum.text()),
            n => sum.add(&buffer[..n]),
        }
    }
}

/// Every file below a folder, counted in `meter` while it goes on.
pub async fn everything(
    api: &dyn StorageApi,
    at: &At,
    folder: &str,
    show: Show,
    meter: &Meter,
) -> Result<Vec<Object>, CloudError> {
    let what = Listing {
        prefix: folder.to_string(),
        deep: true,
        glob: None,
        show,
    };
    let (mut all, mut token) = (vec![], None);
    loop {
        let page = api.page(at, &what, token.as_deref()).await?;
        meter.files.fetch_add(page.files.len() as u64, Relaxed);
        meter.bytes.fetch_add(page.files.iter().map(|o| o.size).sum(), Relaxed);
        all.extend(page.files);
        match page.next {
            Some(next) if token.as_ref() != Some(&next) => token = Some(next),
            Some(_) => return Err(CloudError::unexpected("The list did not end.")),
            None => return Ok(all),
        }
    }
}

/// The start of a file, unpacked when it is kept packed. The second value says that this is all of it.
/// `seen` counts what has arrived.
pub async fn beginning(
    api: &dyn StorageApi,
    at: &At,
    o: &Object,
    most: u64,
    seen: &AtomicU64,
) -> Result<(Vec<u8>, bool), CloudError> {
    if o.size == 0 {
        return Ok((vec![], true));
    }
    let mut stream = api.read(at, o, 0, Some(most)).await?;
    let mut bytes = Vec::with_capacity(most.min(o.size) as usize);
    while let Some(b) = stream.next().await {
        bytes.extend_from_slice(&b?);
        seen.store(bytes.len() as u64, Relaxed);
    }
    let whole = o.size <= most;
    // Also a file such as events.json.gz, which is packed by its own type.
    if !bytes.starts_with(&[0x1f, 0x8b]) {
        return Ok((bytes, whole));
    }
    // A small file can hold very much when it is packed, so what comes out is limited too.
    let mut plain = vec![];
    let limit = most.saturating_mul(4);
    let mut from = flate2::read::MultiGzDecoder::new(&bytes[..]).take(limit);
    let mut buffer = [0; 16 * 1024];
    let mut end = false;
    while let Ok(n) = from.read(&mut buffer) {
        if n == 0 {
            end = true;
            break;
        }
        plain.extend_from_slice(&buffer[..n]);
    }
    let all = whole && end && (plain.len() as u64) < limit;
    Ok((plain, all))
}

/// The files below these paths, with their names in the bucket. Links are not followed.
pub fn files_on_disk(paths: &[PathBuf], folder: &str) -> std::io::Result<Vec<(PathBuf, u64, String)>> {
    fn walk(path: &Path, name: String, out: &mut Vec<(PathBuf, u64, String)>) -> std::io::Result<()> {
        let about = std::fs::symlink_metadata(path)?;
        if about.is_file() {
            out.push((path.to_path_buf(), about.len(), name));
        } else if about.is_dir() {
            let mut inside = std::fs::read_dir(path)?.collect::<Result<Vec<_>, _>>()?;
            inside.sort_by_key(std::fs::DirEntry::file_name);
            for e in inside {
                let leaf = e.file_name().to_string_lossy().into_owned();
                if leaf != ".DS_Store" {
                    walk(&e.path(), format!("{name}/{leaf}"), out)?;
                }
            }
        }
        Ok(())
    }
    let mut out = vec![];
    for p in paths {
        let leaf = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        walk(p, format!("{folder}{leaf}"), &mut out)?;
    }
    Ok(out)
}
