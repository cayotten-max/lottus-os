//! Async integration tests for `lottus-view-core` folder scanning, loading, and neighbor prefetching.

use std::time::{SystemTime, UNIX_EPOCH};

use image::{ImageFormat, Rgba, RgbaImage};
use lottus_view_core::{
    FolderNavigator, MediaCache, MediaFormat, MediaLoader, generate_demo_animated_gif_bytes,
};

#[tokio::test]
async fn async_folder_scan_load_and_neighbor_prefetch_pipeline() {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock must be after epoch")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("lottus_view_core_test_{unique}"));
    std::fs::create_dir_all(&dir).expect("temp test dir must be created");

    let img_a = RgbaImage::from_pixel(10, 10, Rgba([0x0F, 0x0B, 0x1A, 0xFF]));
    let img_b = RgbaImage::from_pixel(12, 8, Rgba([0x9D, 0x4E, 0xDD, 0xFF]));
    let gif_bytes = generate_demo_animated_gif_bytes().expect("demo GIF bytes must generate");

    let path_1 = dir.join("frame_1.png");
    let path_2 = dir.join("frame_2.gif");
    let path_10 = dir.join("frame_10.png");
    let ignored = dir.join("readme.txt");

    img_a
        .save_with_format(&path_1, ImageFormat::Png)
        .expect("save frame_1.png");
    std::fs::write(&path_2, &gif_bytes).expect("save frame_2.gif");
    img_b
        .save_with_format(&path_10, ImageFormat::Png)
        .expect("save frame_10.png");
    std::fs::write(&ignored, b"ignore me").expect("save readme.txt");

    let nav = FolderNavigator::scan_around_async(path_2.clone())
        .await
        .expect("folder scan must succeed");
    assert_eq!(nav.len(), 3);
    assert_eq!(nav.position_label().as_deref(), Some("2 / 3"));

    let loader = MediaLoader::new(MediaCache::with_defaults());
    let media = loader
        .load(path_2.clone())
        .await
        .expect("GIF load must succeed");
    assert_eq!(media.metadata.format, MediaFormat::Gif);
    assert!(media.is_animated());
    assert!(loader.cache().contains(&path_2));

    // Prefetch neighbors asynchronously and verify they populate the cache.
    loader.prefetch_neighbors(nav.neighbor_paths());
    for _ in 0..40 {
        if loader.cache().contains(&path_1) && loader.cache().contains(&path_10) {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(15)).await;
    }

    assert!(loader.cache().contains(&path_1));
    assert!(loader.cache().contains(&path_10));

    let _ = std::fs::remove_dir_all(&dir);
}
