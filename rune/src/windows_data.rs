use std::path::Path;
use windows::{
    ApplicationModel::DataTransfer::{
        Clipboard, ClipboardHistoryItemsResultStatus, DataPackageView, StandardDataFormats,
    },
    Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat},
    Storage::{
        FileProperties::{ThumbnailMode, ThumbnailType},
        StorageFile,
        Streams::{Buffer, DataReader},
    },
    core::{HSTRING, Result},
};

pub enum CopyItem {
    Text(String),
    Picture(arboard::ImageData<'static>),
}

pub fn thumbnail(path: &Path) -> Result<Option<Vec<u8>>> {
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.join()?;
    let thumbnail = file
        .GetThumbnailAsyncOverloadDefaultOptions(ThumbnailMode::SingleItem, 288)
        .and_then(|request| request.join());
    if let Ok(image) = thumbnail
        && image.Type()? == ThumbnailType::Image
    {
        return read_preview(image.Size()?, image.GetInputStreamAt(0)?);
    }
    if !matches!(
        crate::platform::media_kind(path),
        Some(crate::platform::MediaKind::Video)
    ) {
        return Ok(None);
    }
    use windows::Media::Editing::{MediaClip, MediaComposition, VideoFramePrecision};
    let clip = MediaClip::CreateFromFileAsync(&file)?.join()?;
    let mut time = clip.OriginalDuration()?;
    time.Duration = (time.Duration / 5).min(20_000_000);
    let composition = MediaComposition::new()?;
    composition.Clips()?.Append(&clip)?;
    let frame = composition
        .GetThumbnailAsync(time, 288, 0, VideoFramePrecision::NearestFrame)?
        .join()?;
    read_preview(frame.Size()?, frame.GetInputStreamAt(0)?)
}
fn read_preview(
    size: u64,
    input: windows::Storage::Streams::IInputStream,
) -> Result<Option<Vec<u8>>> {
    if !(1..=2_097_152).contains(&size) {
        return Ok(None);
    }
    let reader = DataReader::CreateDataReader(&input)?;
    if reader.LoadAsync(size as u32)?.join()? != size as u32 {
        return Ok(None);
    }
    let mut bytes = vec![0; size as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(Some(bytes))
}
fn decode(content: DataPackageView, images: bool) -> Result<Option<CopyItem>> {
    if content.Contains(&StandardDataFormats::Text()?)? {
        let text = content.GetTextAsync()?.join()?.to_string();
        return Ok((!text.trim().is_empty() && text.len() <= 8192).then_some(CopyItem::Text(text)));
    }
    if !images || !content.Contains(&StandardDataFormats::Bitmap()?)? {
        return Ok(None);
    }
    let stream = content.GetBitmapAsync()?.join()?.OpenReadAsync()?.join()?;
    let decoder = BitmapDecoder::CreateAsync(&stream)?.join()?;
    let (width, height) = (decoder.PixelWidth()?, decoder.PixelHeight()?);
    if !(1..=2_000_000).contains(&width.saturating_mul(height)) {
        return Ok(None);
    }
    let bitmap = decoder
        .GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Rgba8, BitmapAlphaMode::Straight)?
        .join()?;
    let buffer = Buffer::Create(width * height * 4)?;
    bitmap.CopyToBuffer(&buffer)?;
    let mut bytes = vec![0; (width * height * 4) as usize];
    DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
    Ok(Some(CopyItem::Picture(arboard::ImageData {
        width: width as usize,
        height: height as usize,
        bytes: bytes.into(),
    })))
}
pub fn history() -> Result<Option<Vec<CopyItem>>> {
    let _apartment = crate::devices::Apartment::clipboard()?;
    if !Clipboard::IsHistoryEnabled()? {
        return Ok(None);
    }
    let result = Clipboard::GetHistoryItemsAsync()?.join()?;
    if result.Status()? != ClipboardHistoryItemsResultStatus::Success {
        return Ok(None);
    }
    let items = result.Items()?;
    let mut history = Vec::new();
    let mut pictures = 0;
    for index in 0..items.Size()?.min(25) {
        if let Ok(Some(item)) = items
            .GetAt(index)
            .and_then(|entry| entry.Content())
            .and_then(|content| decode(content, pictures < 3))
        {
            if matches!(item, CopyItem::Picture(_)) {
                pictures += 1
            }
            history.push(item);
            if history.len() == 12 {
                break;
            }
        }
    }
    Ok(Some(history))
}
#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "requires media fixtures"]
    fn native_thumbnails() {
        let _apartment = crate::devices::Apartment::open().unwrap();
        for key in ["OI_SAMPLE_VIDEO", "OI_SAMPLE_IMAGE"] {
            let file = std::env::var_os(key).unwrap();
            let bytes = super::thumbnail(std::path::Path::new(&file))
                .unwrap()
                .unwrap();
            assert!(bytes.len() > 64);
        }
    }
}
