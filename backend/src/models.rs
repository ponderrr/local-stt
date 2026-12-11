//! The Whisper models on offer, where they live on disk, and how to fetch them.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Model {
    Base,
    Small,
    LargeV3Turbo,
}

/// One row of the model list shown in the UI.
#[derive(Serialize)]
pub struct Row {
    id: Model,
    megabytes: u32,
    downloaded: bool,
}

impl Model {
    pub const ALL: [Self; 3] = [Self::Base, Self::Small, Self::LargeV3Turbo];

    const fn file(self) -> &'static str {
        match self {
            Self::Base => "ggml-base.bin",
            Self::Small => "ggml-small.bin",
            Self::LargeV3Turbo => "ggml-large-v3-turbo.bin",
        }
    }

    const fn megabytes(self) -> u32 {
        match self {
            Self::Base => 148,
            Self::Small => 488,
            Self::LargeV3Turbo => 1_620,
        }
    }

    pub fn path(self) -> PathBuf {
        crate::settings::home().join("models").join(self.file())
    }

    pub fn row(self) -> Row {
        Row {
            id: self,
            megabytes: self.megabytes(),
            downloaded: self.path().is_file(),
        }
    }

    /// Streams the model to disk, reporting `(bytes done, bytes total)` after each MiB.
    /// Writes to a `.part` file first so a cut-off download never looks finished.
    pub fn download(self, mut progress: impl FnMut(u64, u64)) -> Result<(), String> {
        let url = format!(
            "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}",
            self.file()
        );
        let body = ureq::get(&url)
            .call()
            .map_err(|e| e.to_string())?
            .into_body();
        let total = body.content_length().unwrap_or(0);
        let mut reader = body.into_reader();
        let part = self.path().with_extension("part");
        fs::create_dir_all(part.parent().unwrap_or(&part)).map_err(|e| e.to_string())?;
        let mut file = File::create(&part).map_err(|e| e.to_string())?;
        let mut done = 0;
        loop {
            let copied =
                io::copy(&mut (&mut reader).take(1 << 20), &mut file).map_err(|e| e.to_string())?;
            if copied == 0 {
                break;
            }
            done += copied;
            progress(done, total);
        }
        fs::rename(part, self.path()).map_err(|e| e.to_string())
    }
}
