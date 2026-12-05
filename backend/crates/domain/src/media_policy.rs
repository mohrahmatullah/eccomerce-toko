//! Kebijakan unggahan media (FRD SEC-36): purpose per role, mime, ukuran, durasi, privasi. Murni, tanpa I/O.

pub const MAX_PHOTO_BYTES: i64 = 5 * 1024 * 1024;
pub const MAX_VIDEO_BYTES: i64 = 30 * 1024 * 1024;
pub const MAX_VIDEO_SECS: u32 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Buyer,
    Seller,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Ktp,
    Selfie,
    Store,
    Product,
    DisputePhoto,
    DisputeVideo,
    Handover,
    DeliveryFail,
    Avatar,
}

impl Purpose {
    pub const ALL: [Self; 9] = [
        Self::Ktp,
        Self::Selfie,
        Self::Store,
        Self::Product,
        Self::DisputePhoto,
        Self::DisputeVideo,
        Self::Handover,
        Self::DeliveryFail,
        Self::Avatar,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ktp => "KTP",
            Self::Selfie => "SELFIE",
            Self::Store => "STORE",
            Self::Product => "PRODUCT",
            Self::DisputePhoto => "DISPUTE_PHOTO",
            Self::DisputeVideo => "DISPUTE_VIDEO",
            Self::Handover => "HANDOVER",
            Self::DeliveryFail => "DELIVERY_FAIL",
            Self::Avatar => "AVATAR",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }

    /// Matriks Gate 0: pembeli hanya bukti komplain dan avatar; penjual semua purpose.
    pub fn allowed_for(self, role: Role) -> bool {
        match role {
            Role::Seller => true,
            Role::Buyer => matches!(self, Self::DisputePhoto | Self::DisputeVideo | Self::Avatar),
        }
    }

    /// Privat = hanya lewat signed URL berumur pendek; publik = STORE, PRODUCT, AVATAR.
    pub fn is_private(self) -> bool {
        !matches!(self, Self::Store | Self::Product | Self::Avatar)
    }

    /// Foto bukti serah-terima: EXIF GPS dibuang dari berkas tetapi koordinatnya disimpan terpisah.
    pub fn keeps_gps_as_evidence(self) -> bool {
        matches!(self, Self::Handover | Self::DeliveryFail)
    }

    pub fn is_video(self) -> bool {
        matches!(self, Self::DisputeVideo)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Jpeg,
    Png,
    Webp,
    Mp4,
}

impl Kind {
    pub fn from_mime(m: &str) -> Option<Self> {
        match m {
            "image/jpeg" => Some(Self::Jpeg),
            "image/png" => Some(Self::Png),
            "image/webp" => Some(Self::Webp),
            "video/mp4" => Some(Self::Mp4),
            _ => None,
        }
    }

    pub fn mime(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
            Self::Mp4 => "video/mp4",
        }
    }

    pub fn is_video(self) -> bool {
        self == Self::Mp4
    }

    pub fn max_bytes(self) -> i64 {
        if self.is_video() {
            MAX_VIDEO_BYTES
        } else {
            MAX_PHOTO_BYTES
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Issue {
    MimeNotAllowed,
    SizeExceeded,
    MimeMismatch,
    HashMismatch,
    ObjectMissing,
    DurationExceeded,
}

impl Issue {
    pub fn code(self) -> &'static str {
        match self {
            Self::MimeNotAllowed => "MIME_NOT_ALLOWED",
            Self::SizeExceeded => "SIZE_EXCEEDED",
            Self::MimeMismatch => "MIME_MISMATCH",
            Self::HashMismatch => "HASH_MISMATCH",
            Self::ObjectMissing => "OBJECT_MISSING",
            Self::DurationExceeded => "DURATION_EXCEEDED",
        }
    }
}

/// Validasi permintaan presign: mime di daftar, jenis cocok dengan purpose (video hanya `DISPUTE_VIDEO`,
/// foto selain itu), ukuran 1..=batas jenis. Mengembalikan jenis berkas.
pub fn check_presign(purpose: Purpose, mime: &str, size_bytes: i64) -> Result<Kind, Issue> {
    let kind = Kind::from_mime(mime).ok_or(Issue::MimeNotAllowed)?;
    if kind.is_video() != purpose.is_video() {
        return Err(Issue::MimeNotAllowed);
    }
    if size_bytes < 1 || size_bytes > kind.max_bytes() {
        return Err(Issue::SizeExceeded);
    }
    Ok(kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buyer_only_gets_dispute_and_avatar() {
        for p in Purpose::ALL {
            let want = matches!(
                p,
                Purpose::DisputePhoto | Purpose::DisputeVideo | Purpose::Avatar
            );
            assert_eq!(p.allowed_for(Role::Buyer), want, "{p:?}");
            assert!(p.allowed_for(Role::Seller), "{p:?}");
        }
    }

    #[test]
    fn privacy_matches_gate0() {
        let private: Vec<_> = Purpose::ALL
            .into_iter()
            .filter(|p| p.is_private())
            .map(Purpose::as_str)
            .collect();
        assert_eq!(
            private,
            [
                "KTP",
                "SELFIE",
                "DISPUTE_PHOTO",
                "DISPUTE_VIDEO",
                "HANDOVER",
                "DELIVERY_FAIL"
            ]
        );
    }

    #[test]
    fn purpose_round_trips() {
        for p in Purpose::ALL {
            assert_eq!(Purpose::parse(p.as_str()), Some(p));
        }
        assert_eq!(Purpose::parse("ktp"), None);
    }

    #[test]
    fn presign_limits() {
        let mb = 1024 * 1024;
        assert_eq!(
            check_presign(Purpose::Product, "image/webp", mb),
            Ok(Kind::Webp)
        );
        assert_eq!(
            check_presign(Purpose::Product, "image/gif", mb),
            Err(Issue::MimeNotAllowed)
        );
        assert_eq!(
            check_presign(Purpose::Product, "image/jpeg", 6 * mb),
            Err(Issue::SizeExceeded)
        );
        assert_eq!(
            check_presign(Purpose::Product, "image/jpeg", 5 * mb),
            Ok(Kind::Jpeg)
        );
        assert_eq!(
            check_presign(Purpose::DisputeVideo, "video/mp4", 31 * mb),
            Err(Issue::SizeExceeded)
        );
        assert_eq!(
            check_presign(Purpose::DisputeVideo, "video/mp4", 20 * mb),
            Ok(Kind::Mp4)
        );
        // video untuk purpose foto dan sebaliknya ditolak
        assert_eq!(
            check_presign(Purpose::Product, "video/mp4", mb),
            Err(Issue::MimeNotAllowed)
        );
        assert_eq!(
            check_presign(Purpose::DisputeVideo, "image/jpeg", mb),
            Err(Issue::MimeNotAllowed)
        );
        assert_eq!(
            check_presign(Purpose::Product, "image/jpeg", 0),
            Err(Issue::SizeExceeded)
        );
    }

    #[test]
    fn only_handover_proofs_keep_gps() {
        for p in Purpose::ALL {
            assert_eq!(
                p.keeps_gps_as_evidence(),
                matches!(p, Purpose::Handover | Purpose::DeliveryFail)
            );
        }
    }
}
