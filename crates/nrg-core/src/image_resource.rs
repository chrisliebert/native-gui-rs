use crate::{GuiError, GuiResult};

/// Maximum RGBA8 byte length of one in-memory image resource.
pub const MAX_IMAGE_RESOURCE_BYTES: usize = 64 * 1024 * 1024;

/// Maximum combined RGBA8 byte length retained by one `Ui`.
pub const MAX_IMAGE_RESOURCE_BYTES_PER_UI: usize = 256 * 1024 * 1024;

/// Stable identifier for an image resource owned by one `Ui`.
///
/// IDs are monotonic for the lifetime of their owner and are not reused after
/// release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ImageResourceId(pub u64);

/// Validated, row-major RGBA8 image pixels.
///
/// Image resources accept pixels directly; this type does not decode paths or
/// encoded image formats. Each resource is limited to
/// [`MAX_IMAGE_RESOURCE_BYTES`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageData {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl ImageData {
    /// Creates an RGBA8 image after checking dimensions, byte arithmetic,
    /// resource bounds, and the exact buffer length.
    pub fn from_rgba(width: u32, height: u32, pixels: Vec<u8>) -> GuiResult<Self> {
        let data = Self {
            width,
            height,
            pixels,
        };
        data.validate()?;
        Ok(data)
    }

    /// Revalidates this image before it crosses a backend boundary.
    pub fn validate(&self) -> GuiResult<()> {
        let expected = expected_rgba_bytes(self.width, self.height)?;
        if self.pixels.len() != expected {
            return Err(GuiError::Backend(format!(
                "Image data expects {expected} RGBA bytes, found {}",
                self.pixels.len()
            )));
        }
        Ok(())
    }

    /// Image width in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Image height in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Row-major RGBA8 bytes.
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub(crate) fn byte_len(&self) -> usize {
        self.pixels.len()
    }
}

fn expected_rgba_bytes(width: u32, height: u32) -> GuiResult<usize> {
    if width == 0 || height == 0 {
        return Err(GuiError::Backend(
            "Image data dimensions must be positive".to_owned(),
        ));
    }

    let expected = usize::try_from(width)
        .ok()
        .and_then(|width| {
            usize::try_from(height)
                .ok()
                .and_then(|height| width.checked_mul(height))
        })
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| GuiError::Backend("Image data dimensions overflow byte count".to_owned()))?;

    if expected > MAX_IMAGE_RESOURCE_BYTES {
        return Err(GuiError::Backend(format!(
            "Image resource exceeds the {MAX_IMAGE_RESOURCE_BYTES}-byte limit"
        )));
    }
    Ok(expected)
}

pub(crate) fn checked_total_bytes(current: usize, additional: usize) -> GuiResult<usize> {
    current
        .checked_add(additional)
        .filter(|total| *total <= MAX_IMAGE_RESOURCE_BYTES_PER_UI)
        .ok_or(GuiError::ResourceExhausted {
            operation: "image resource allocation",
            code: None,
        })
}

/// RGBA image-resource operations implemented by a backend.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ImageResourceCapabilities {
    /// Bounded in-memory RGBA8 images can be loaded and released.
    pub rgba: bool,
}

impl ImageResourceCapabilities {
    /// Returns a capability set with every operation disabled.
    pub const fn none() -> Self {
        Self { rgba: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::MockBackend;
    use crate::Ui;

    fn rgba(width: u32, height: u32) -> ImageData {
        ImageData::from_rgba(width, height, vec![7; width as usize * height as usize * 4]).unwrap()
    }

    #[test]
    fn rgba_data_validates_dimensions_lengths_overflow_and_bounds() {
        assert!(ImageData::from_rgba(0, 1, Vec::new()).is_err());
        assert!(ImageData::from_rgba(1, 0, Vec::new()).is_err());
        assert!(ImageData::from_rgba(2, 1, vec![0; 7]).is_err());
        assert!(ImageData::from_rgba(u32::MAX, u32::MAX, Vec::new()).is_err());
        assert!(
            ImageData::from_rgba((MAX_IMAGE_RESOURCE_BYTES / 4 + 1) as u32, 1, Vec::new()).is_err()
        );

        let image = ImageData::from_rgba(2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]).unwrap();
        assert_eq!(image.width(), 2);
        assert_eq!(image.height(), 1);
        assert_eq!(image.pixels(), &[1, 2, 3, 4, 5, 6, 7, 8]);
    }

    #[test]
    fn image_resources_have_stable_lookup_and_release_lifecycle() {
        let mut ui = Ui::new(MockBackend::default());
        let first_data = rgba(2, 1);
        let first = ui.load_image_resource(&first_data).unwrap();
        assert_eq!(first, ImageResourceId(1));
        assert!(ui.image_resource_is_live(first));
        assert_eq!(ui.backend().image_resource(first), Some(&first_data));

        ui.release_image_resource(first).unwrap();
        assert!(!ui.image_resource_is_live(first));
        assert_eq!(ui.backend().image_resource(first), None);
        assert_eq!(
            ui.release_image_resource(first),
            Err(GuiError::Backend("Image resource not found: 1".to_owned()))
        );

        let second = ui.load_image_resource(&rgba(1, 1)).unwrap();
        assert_eq!(second, ImageResourceId(2));
        assert!(ui.image_resource_is_live(second));
    }

    #[test]
    fn refused_resource_operations_are_transactional() {
        let mut backend = MockBackend::default();
        backend.set_image_resource_capabilities(ImageResourceCapabilities::none());
        let mut ui = Ui::new(backend);
        let data = rgba(1, 1);

        assert_eq!(
            ui.load_image_resource(&data),
            Err(GuiError::UnsupportedCapability(
                "image_resource_rgba".to_owned()
            ))
        );
        assert!(!ui.image_resource_is_live(ImageResourceId(1)));
        assert!(ui.backend().image_resources.is_empty());

        ui.backend_mut()
            .set_image_resource_capabilities(ImageResourceCapabilities { rgba: true });
        let id = ui.load_image_resource(&data).unwrap();
        assert_eq!(id, ImageResourceId(1));

        ui.backend_mut()
            .set_image_resource_capabilities(ImageResourceCapabilities::none());
        assert_eq!(
            ui.release_image_resource(id),
            Err(GuiError::UnsupportedCapability(
                "image_resource_rgba".to_owned()
            ))
        );
        assert!(ui.image_resource_is_live(id));
        assert_eq!(ui.backend().image_resource(id), Some(&data));

        ui.backend_mut()
            .set_image_resource_capabilities(ImageResourceCapabilities { rgba: true });
        ui.release_image_resource(id).unwrap();
        assert!(!ui.image_resource_is_live(id));
    }

    #[test]
    fn per_ui_byte_bound_refuses_before_provider_or_id_mutation() {
        let mut ui = Ui::new(MockBackend::default());
        assert!(matches!(
            checked_total_bytes(MAX_IMAGE_RESOURCE_BYTES_PER_UI, 4),
            Err(GuiError::ResourceExhausted {
                operation: "image resource allocation",
                ..
            })
        ));
        assert_eq!(checked_total_bytes(4, 8).unwrap(), 12);
        assert_eq!(
            ui.load_image_resource(&rgba(1, 1)).unwrap(),
            ImageResourceId(1)
        );
    }

    #[test]
    fn ui_revalidates_image_data_before_backend_calls() {
        let mut ui = Ui::new(MockBackend::default());
        let invalid = ImageData {
            width: 2,
            height: 1,
            pixels: vec![0; 7],
        };

        assert!(ui.load_image_resource(&invalid).is_err());
        assert!(ui.backend().image_resources.is_empty());
        assert_eq!(ui.widget_count(), 0);
    }
}
