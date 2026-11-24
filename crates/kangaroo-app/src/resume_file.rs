//! Pick a resume document and turn it into the text the brief engine reads.
//!
//! The picker is AppKit's, opened from the main thread. Word files are read by
//! AppKit's document importer and PDFs by PDFKit; neither leaves the machine.
//! The form keeps the extracted text and the file's name, not the file itself.

/// A file the candidate chose, with the text taken from it.
#[derive(Clone, Debug)]
pub struct Picked {
    pub name: String,
    pub text: String,
}

#[cfg(target_os = "macos")]
pub fn pick() -> Result<Option<Picked>, String> {
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
    use objc2::{
        AnyThread as _, MainThreadMarker, extern_class, extern_conformance, extern_methods,
        msg_send,
    };
    use objc2_app_kit::{
        NSAttributedStringDocumentFormats, NSAttributedStringDocumentReadingOptionKey,
        NSDocumentTypeDocumentOption, NSModalResponseOK, NSOfficeOpenXMLTextDocumentType,
        NSOpenPanel,
    };
    use objc2_foundation::{NSArray, NSDictionary, NSMutableDictionary, NSString, NSURL};
    use objc2_uniform_type_identifiers::UTType;

    // PDFKit has no objc2 binding in the pinned crate set, and only two methods
    // are needed. Declare them here instead of adding a dependency.
    #[link(name = "PDFKit", kind = "framework")]
    unsafe extern "C" {}

    extern_class!(
        #[unsafe(super(NSObject))]
        #[name = "PDFDocument"]
        struct PdfDocument;
    );
    extern_conformance!(
        unsafe impl NSObjectProtocol for PdfDocument {}
    );

    impl PdfDocument {
        extern_methods!(
            #[unsafe(method(initWithURL:))]
            #[unsafe(method_family = init)]
            fn init_with_url(this: Allocated<Self>, url: &NSURL) -> Option<Retained<Self>>;

            #[unsafe(method(string))]
            fn string(&self) -> Option<Retained<NSString>>;
        );
    }

    let Some(mtm) = MainThreadMarker::new() else {
        return Err("The resume picker can only open on the main thread.".to_owned());
    };
    let panel = NSOpenPanel::openPanel(mtm);
    panel.setCanChooseFiles(true);
    panel.setCanChooseDirectories(false);
    panel.setAllowsMultipleSelection(false);
    panel.setTitle(Some(&NSString::from_str("Choose your resume")));
    let allowed = ["docx", "pdf"]
        .into_iter()
        .filter_map(|extension| UTType::typeWithFilenameExtension(&NSString::from_str(extension)))
        .collect::<Vec<_>>();
    let types = unsafe {
        NSArray::<UTType>::initWithObjects_count(
            NSArray::alloc(),
            allowed.as_ptr().cast_mut().cast(),
            allowed.len(),
        )
    };
    panel.setAllowedContentTypes(&types);
    if panel.runModal() != NSModalResponseOK {
        return Ok(None);
    }
    let Some(url) = panel.URLs().firstObject() else {
        return Ok(None);
    };
    let name = url
        .lastPathComponent()
        .map(|component| component.to_string())
        .unwrap_or_else(|| "resume".to_owned());
    let extension = url
        .pathExtension()
        .map(|text| text.to_string().to_ascii_lowercase())
        .unwrap_or_default();
    let text = match extension.as_str() {
        "docx" => {
            // Force AppKit's Office Open XML importer rather than relying on
            // best-effort detection, which can fall through to raw bytes.
            let options =
                NSMutableDictionary::<NSAttributedStringDocumentReadingOptionKey, AnyObject>::new();
            unsafe {
                let _: () = msg_send![
                    &*options,
                    setObject: NSOfficeOpenXMLTextDocumentType,
                    forKey: NSDocumentTypeDocumentOption
                ];
            }
            let options: &NSDictionary<NSAttributedStringDocumentReadingOptionKey, AnyObject> =
                unsafe { &*(&*options as *const _ as *const NSDictionary<_, _>) };
            let attributed = unsafe {
                objc2_foundation::NSAttributedString::initWithURL_options_documentAttributes_error(
                    objc2_foundation::NSAttributedString::alloc(),
                    &url,
                    options,
                    None,
                )
            }
            .map_err(|error| format!("Could not read that Word file: {error}"))?;
            attributed.string().to_string()
        }
        "pdf" => {
            let document = PdfDocument::init_with_url(PdfDocument::alloc(), &url)
                .ok_or_else(|| "Could not open that PDF.".to_owned())?;
            document
                .string()
                .map(|text| text.to_string())
                .ok_or_else(|| "That PDF holds no text to read.".to_owned())?
        }
        other => {
            return Err(format!(
                "Unsupported file type '.{other}'. Choose a PDF or DOCX."
            ));
        }
    };
    if text.trim().is_empty() {
        return Err("That file holds no text to read.".to_owned());
    }
    Ok(Some(Picked { name, text }))
}

#[cfg(not(target_os = "macos"))]
pub fn pick() -> Result<Option<Picked>, String> {
    Err("Resume file upload is available on macOS only.".to_owned())
}
