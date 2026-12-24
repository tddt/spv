use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use egui::ColorImage;
use image::AnimationDecoder;
use image::codecs::gif::GifDecoder;
use image::{DynamicImage, ImageReader, RgbaImage};

/// One decoded frame (animated GIFs can produce several).
pub struct FrameData {
    pub rgba: RgbaImage,
    pub delay: Duration,
}

pub struct DecodedImage {
    pub frames: Vec<FrameData>,
    pub width: u32,
    pub height: u32,
    pub animated: bool,
}

impl DecodedImage {
    pub fn first_color_image(&self) -> ColorImage {
        self.frames
            .first()
            .map(|f| to_color_image(&f.rgba))
            .unwrap_or_else(|| ColorImage::new([1, 1], vec![egui::Color32::TRANSPARENT]))
    }
}

pub fn to_color_image(rgba: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied(
        [rgba.width() as usize, rgba.height() as usize],
        rgba.as_raw(),
    )
}

enum Request {
    Thumb { path: PathBuf, size: u32 },
    Full { path: PathBuf },
}

enum Response {
    Thumb {
        path: PathBuf,
        size: u32,
        result: Result<ColorImage, String>,
    },
    Full {
        path: PathBuf,
        result: Result<DecodedImage, String>,
    },
}

struct Lru<K: Eq + std::hash::Hash + Clone, V> {
    entries: HashMap<K, (u64, V)>,
    tick: u64,
    capacity: usize,
}

impl<K: Eq + std::hash::Hash + Clone, V> Lru<K, V> {
    fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            tick: 0,
            capacity,
        }
    }

    fn insert(&mut self, key: K, value: V) {
        self.tick += 1;
        self.entries.insert(key, (self.tick, value));
        if self.entries.len() > self.capacity {
            if let Some(oldest) = self
                .entries
                .iter()
                .min_by_key(|(_, (t, _))| *t)
                .map(|(k, _)| k.clone())
            {
                self.entries.remove(&oldest);
            }
        }
    }

    fn get(&self, key: &K) -> Option<&V> {
        self.entries.get(key).map(|(_, v)| v)
    }

    fn clear(&mut self) {
        self.entries.clear();
    }
}

pub struct ImageCache {
    tx: mpsc::Sender<Request>,
    rx: mpsc::Receiver<Response>,
    thumbs: Lru<(PathBuf, u32), Arc<ColorImage>>,
    fulls: Lru<PathBuf, Arc<DecodedImage>>,
    in_flight_thumbs: HashSet<(PathBuf, u32)>,
    in_flight_fulls: HashSet<PathBuf>,
    errors: HashMap<PathBuf, String>,
}

impl ImageCache {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<Request>();
        let (res_tx, res_rx) = mpsc::channel::<Response>();
        let req_rx = Arc::new(Mutex::new(req_rx));

        let workers = 4.max(
            std::thread::available_parallelism()
                .map(|n| n.get())
                .unwrap_or(4)
                / 2,
        );
        for _ in 0..workers {
            let req_rx = Arc::clone(&req_rx);
            let res_tx = res_tx.clone();
            std::thread::spawn(move || {
                loop {
                    let req = {
                        let Ok(guard) = req_rx.lock() else { break };
                        guard.recv()
                    };
                    let Ok(req) = req else { break };
                    let response = match req {
                        Request::Thumb { path, size } => Response::Thumb {
                            path: path.clone(),
                            size,
                            result: decode_thumbnail(&path, size),
                        },
                        Request::Full { path } => Response::Full {
                            path: path.clone(),
                            result: decode_full(&path),
                        },
                    };
                    if res_tx.send(response).is_err() {
                        break;
                    }
                }
            });
        }

        Self {
            tx: req_tx,
            rx: res_rx,
            thumbs: Lru::new(800),
            fulls: Lru::new(4),
            in_flight_thumbs: HashSet::new(),
            in_flight_fulls: HashSet::new(),
            errors: HashMap::new(),
        }
    }

    pub fn thumb(&self, path: &PathBuf, size: u32) -> Option<Arc<ColorImage>> {
        self.thumbs.get(&(path.clone(), size)).cloned()
    }

    pub fn request_thumb(&mut self, path: &PathBuf, size: u32) {
        let key = (path.clone(), size);
        if self.thumbs.get(&key).is_some()
            || self.in_flight_thumbs.contains(&key)
            || self.errors.contains_key(path)
        {
            return;
        }
        self.in_flight_thumbs.insert(key.clone());
        if self
            .tx
            .send(Request::Thumb {
                path: path.clone(),
                size,
            })
            .is_err()
        {
            self.in_flight_thumbs.remove(&key);
        }
    }

    pub fn full(&self, path: &PathBuf) -> Option<Arc<DecodedImage>> {
        self.fulls.get(path).cloned()
    }

    pub fn request_full(&mut self, path: &PathBuf) {
        if self.fulls.get(path).is_some()
            || self.in_flight_fulls.contains(path)
            || self.errors.contains_key(path)
        {
            return;
        }
        self.in_flight_fulls.insert(path.clone());
        if self.tx.send(Request::Full { path: path.clone() }).is_err() {
            self.in_flight_fulls.remove(path);
        }
    }

    pub fn error(&self, path: &PathBuf) -> Option<&str> {
        self.errors.get(path).map(|s| s.as_str())
    }

    /// Drain completed background decodes. Returns true if anything changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(resp) = self.rx.try_recv() {
            changed = true;
            match resp {
                Response::Thumb { path, size, result } => {
                    self.in_flight_thumbs.remove(&(path.clone(), size));
                    match result {
                        Ok(img) => {
                            self.thumbs.insert((path, size), Arc::new(img));
                        }
                        Err(e) => {
                            self.errors.insert(path, e);
                        }
                    }
                }
                Response::Full { path, result } => {
                    self.in_flight_fulls.remove(&path);
                    match result {
                        Ok(img) => {
                            self.fulls.insert(path, Arc::new(img));
                        }
                        Err(e) => {
                            self.errors.insert(path, e);
                        }
                    }
                }
            }
        }
        changed
    }

    pub fn invalidate(&mut self, path: &PathBuf) {
        self.fulls.entries.remove(path);
        self.errors.remove(path);
        self.thumbs.entries.retain(|(p, _), _| p != path);
        self.in_flight_fulls.remove(path);
        self.in_flight_thumbs.retain(|(p, _)| p != path);
    }

    pub fn clear(&mut self) {
        self.thumbs.clear();
        self.fulls.clear();
        self.errors.clear();
    }
}

type BufReader = std::io::BufReader<std::fs::File>;

fn reader_for(path: &PathBuf) -> Result<ImageReader<BufReader>, String> {
    let reader = ImageReader::open(path).map_err(|e| format!("无法打开文件: {e}"))?;
    let mut reader = reader
        .with_guessed_format()
        .map_err(|e| format!("无法识别格式: {e}"))?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    limits.max_image_width = Some(32_768);
    limits.max_image_height = Some(32_768);
    reader.limits(limits);
    Ok(reader)
}

fn decode_full(path: &PathBuf) -> Result<DecodedImage, String> {
    let reader = reader_for(path)?;
    let format = reader.format().ok_or_else(|| "未知图片格式".to_string())?;

    if format == image::ImageFormat::Gif {
        let file = std::fs::File::open(path).map_err(|e| format!("无法打开文件: {e}"))?;
        if let Ok(decoder) = GifDecoder::new(std::io::BufReader::new(file)) {
            let mut frames = Vec::new();
            let mut total_pixels = 0u64;
            for frame in decoder.into_frames().take(240) {
                let Ok(frame) = frame else { break };
                let delay: Duration = frame.delay().into();
                let rgba = frame.into_buffer();
                total_pixels += rgba.width() as u64 * rgba.height() as u64;
                if total_pixels > 120_000_000 {
                    break;
                }
                let delay = if delay.is_zero() {
                    Duration::from_millis(100)
                } else {
                    delay
                };
                frames.push(FrameData { rgba, delay });
            }
            if let Some(first) = frames.first() {
                return Ok(DecodedImage {
                    width: first.rgba.width(),
                    height: first.rgba.height(),
                    animated: frames.len() > 1,
                    frames,
                });
            }
        }
    }

    let img = reader.decode().map_err(|e| format!("解码失败: {e}"))?;
    let rgba = img.to_rgba8();
    Ok(DecodedImage {
        width: rgba.width(),
        height: rgba.height(),
        animated: false,
        frames: vec![FrameData {
            rgba,
            delay: Duration::ZERO,
        }],
    })
}

fn decode_thumbnail(path: &PathBuf, size: u32) -> Result<ColorImage, String> {
    let reader = reader_for(path)?;
    let img = reader.decode().map_err(|e| format!("解码失败: {e}"))?;
    let thumb = DynamicImage::ImageRgba8(img.to_rgba8()).resize(
        size,
        size,
        image::imageops::FilterType::Triangle,
    );
    Ok(to_color_image(&thumb.to_rgba8()))
}
