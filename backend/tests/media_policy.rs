//! media-upload-pipeline 1.1 (N01, N02, N03): kebijakan purpose/mime/ukuran sebagai tes antarmuka publik.

use domain::media_policy::{
    check_presign, Issue, Kind, Purpose, Role, MAX_PHOTO_BYTES, MAX_VIDEO_BYTES,
};

#[test]
fn n01_buyer_cannot_presign_identity_or_product_purposes() {
    for p in [
        Purpose::Ktp,
        Purpose::Selfie,
        Purpose::Store,
        Purpose::Product,
        Purpose::Handover,
        Purpose::DeliveryFail,
    ] {
        assert!(!p.allowed_for(Role::Buyer), "{p:?}");
    }
    for p in [
        Purpose::DisputePhoto,
        Purpose::DisputeVideo,
        Purpose::Avatar,
    ] {
        assert!(p.allowed_for(Role::Buyer), "{p:?}");
    }
}

#[test]
fn n02_gif_is_not_allowed() {
    assert_eq!(
        check_presign(Purpose::Product, "image/gif", 1000),
        Err(Issue::MimeNotAllowed)
    );
    assert_eq!(Issue::MimeNotAllowed.code(), "MIME_NOT_ALLOWED");
}

#[test]
fn n03_photo_over_5mb_and_video_over_30mb_are_rejected() {
    assert_eq!(
        check_presign(Purpose::Product, "image/png", MAX_PHOTO_BYTES + 1),
        Err(Issue::SizeExceeded)
    );
    assert_eq!(
        check_presign(Purpose::DisputeVideo, "video/mp4", MAX_VIDEO_BYTES + 1),
        Err(Issue::SizeExceeded)
    );
    assert_eq!(
        check_presign(Purpose::Product, "image/png", MAX_PHOTO_BYTES),
        Ok(Kind::Png)
    );
    assert_eq!(
        check_presign(Purpose::DisputeVideo, "video/mp4", MAX_VIDEO_BYTES),
        Ok(Kind::Mp4)
    );
}
