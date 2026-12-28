use crate::flc;

#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub enum VideoCodec {
    H264,
    H265,
    Av1,
    Vp9,
}

impl VideoCodec {
    pub const fn as_str(&self) -> &str {
        match self {
            Self::H264 => "libx264",
            Self::H265 => "libx265",
            Self::Av1 => "libsvtav1",
            Self::Vp9 => "libvpx-vp9",
        }
    }

    pub const fn to_vidia(self) -> vidia::media::VideoCodec {
        match self {
            Self::H264 => vidia::media::VideoCodec::H264,
            Self::H265 => vidia::media::VideoCodec::Hevc,
            Self::Av1 => vidia::media::VideoCodec::Av1,
            Self::Vp9 => vidia::media::VideoCodec::Vp9,
        }
    }

    pub const fn as_codec_name(self) -> &'static str {
        match self {
            Self::H264 => "h264",
            Self::H265 => "h265",
            Self::Av1 => "av1",
            Self::Vp9 => "vp9",
        }
    }
}

impl std::str::FromStr for VideoCodec {
    type Err = String;

    fn from_str(codec: &str) -> Result<Self, Self::Err> {
        match codec.to_lowercase().as_str() {
            "h264" | "libx264" => Ok(Self::H264),
            "h265" | "hevc" | "libx265" => Ok(Self::H265),
            "av1" | "libaom-av1" | "libsvtav1" | "svtav1" => Ok(Self::Av1),
            "vp9" | "libvpx-vp9" => Ok(Self::Vp9),
            _ => Err(flc!("core_unknown_codec", codec = codec)),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum NoiseReductionMethod {
    #[default]
    None,
    Hqdn3d,
}

impl NoiseReductionMethod {
    pub const fn as_str(&self) -> &str {
        match self {
            Self::None => "none",
            Self::Hqdn3d => "hqdn3d",
        }
    }
}

impl std::str::FromStr for NoiseReductionMethod {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "none" => Ok(Self::None),
            "hqdn3d" => Ok(Self::Hqdn3d),
            _ => Err(format!("Unknown noise reduction method: {s}")),
        }
    }
}

/// The quality number of the optimizer is a quantiser of H.264 (the old CRF), which vidia turns into the same quality for every codec.
pub fn quality_from_crf(crf: u32) -> vidia::encode::Quality {
    vidia::encode::Quality::of_qp(f64::from(crf))
}
