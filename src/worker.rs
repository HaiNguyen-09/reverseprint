use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use windows::core::{GUID, HSTRING};
use windows::Win32::Storage::Xps::Printing::{
    IPrintDocumentPackageTarget, IPrintDocumentPackageTargetFactory,
    PrintDocumentPackageTargetFactory, ID_DOCUMENTPACKAGETARGET_MSXPS,
    ID_DOCUMENTPACKAGETARGET_OPENXPS,
};
use windows::Win32::Storage::Xps::{
    IXpsDocumentPackageTarget, IXpsOMDocument, IXpsOMDocumentSequence, IXpsOMObjectFactory1,
    IXpsOMPackage, IXpsOMPackageWriter, IXpsOMPage, IXpsOMPageReference, XpsOMObjectFactory,
    XPS_SIZE,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
    COINIT_MULTITHREADED,
};

struct ComGuard;

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe {
            CoUninitialize();
        }
    }
}

pub fn log_worker_error(err: &str) {
    let dir = env::temp_dir().join("reverse-print");
    let _ = fs::create_dir_all(&dir);
    let log_path = dir.join("worker.log");
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
        let _ = writeln!(file, "{err}");
    }
}

struct ReversedDoc {
    doc: IXpsOMDocument,
    pages: Vec<IXpsOMPageReference>,
}

pub fn run_worker(oxps_path: &str, printer_name: &str) -> Result<(), String> {
    let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    if hr.is_err() {
        return Err(format!("CoInitializeEx failed: {:?}", hr));
    }
    let _com_guard = ComGuard;

    let result = process_job(oxps_path, printer_name);
    let _ = fs::remove_file(Path::new(oxps_path));
    result
}

fn process_job(oxps_path: &str, printer_name: &str) -> Result<(), String> {
    let factory1: IXpsOMObjectFactory1 = unsafe {
        CoCreateInstance(&XpsOMObjectFactory, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("Create XpsOMObjectFactory failed: {e}"))?
    };

    let path_h = HSTRING::from(oxps_path);
    let package: IXpsOMPackage = unsafe {
        factory1
            .CreatePackageFromFile1(&path_h, false)
            .map_err(|e| format!("CreatePackageFromFile1 failed for {oxps_path}: {e}"))?
            .into()
    };

    let doc_seq: IXpsOMDocumentSequence = unsafe {
        package
            .GetDocumentSequence()
            .map_err(|e| format!("GetDocumentSequence failed: {e}"))?
    };

    let docs = unsafe {
        doc_seq
            .GetDocuments()
            .map_err(|e| format!("GetDocuments failed: {e}"))?
    };

    let doc_count = unsafe { docs.GetCount().map_err(|e| format!("docs.GetCount failed: {e}"))? };
    if doc_count == 0 {
        return Ok(());
    }

    let mut reversed_docs: Vec<ReversedDoc> = Vec::with_capacity(doc_count as usize);
    let mut total_pages: usize = 0;

    for doc_idx in (0..doc_count).rev() {
        let doc = unsafe {
            docs.GetAt(doc_idx)
                .map_err(|e| format!("docs.GetAt({doc_idx}) failed: {e}"))?
        };
        let page_refs = unsafe {
            doc.GetPageReferences()
                .map_err(|e| format!("GetPageReferences failed: {e}"))?
        };
        let page_count = unsafe {
            page_refs
                .GetCount()
                .map_err(|e| format!("page_refs.GetCount failed: {e}"))?
        };
        let mut pages = Vec::with_capacity(page_count as usize);
        for page_idx in (0..page_count).rev() {
            let page_ref = unsafe {
                page_refs
                    .GetAt(page_idx)
                    .map_err(|e| format!("page_refs.GetAt({page_idx}) failed: {e}"))?
            };
            pages.push(page_ref);
            total_pages += 1;
        }
        if !pages.is_empty() {
            reversed_docs.push(ReversedDoc { doc, pages });
        }
    }

    if total_pages == 0 {
        return Ok(());
    }

    // Signal tray to emit "Reverse complete" right before dispatching to the target printer
    println!("REVERSED");
    let _ = io::stdout().flush();

    let target_factory: IPrintDocumentPackageTargetFactory = unsafe {
        CoCreateInstance(&PrintDocumentPackageTargetFactory, None, CLSCTX_INPROC_SERVER)
            .map_err(|e| format!("Create PrintDocumentPackageTargetFactory failed: {e}"))?
    };

    let printer_h = HSTRING::from(printer_name);
    let job_name_h = HSTRING::from("Reverse Print Job");
    let pkg_target: IPrintDocumentPackageTarget = unsafe {
        target_factory
            .CreateDocumentPackageTargetForPrintJob(&printer_h, &job_name_h, None, None)
            .map_err(|e| format!("CreateDocumentPackageTargetForPrintJob failed: {e}"))?
    };

    let target_guid = select_target_guid(&pkg_target)?;
    let xps_target: IXpsDocumentPackageTarget = unsafe {
        pkg_target
            .GetPackageTarget(&target_guid)
            .map_err(|e| format!("GetPackageTarget failed: {e}"))?
    };

    let seq_part_name = unsafe {
        doc_seq
            .GetPartName()
            .map_err(|e| format!("doc_seq.GetPartName failed: {e}"))?
    };

    let writer: IXpsOMPackageWriter = unsafe {
        xps_target
            .GetXpsOMPackageWriter(&seq_part_name, None)
            .map_err(|e| format!("GetXpsOMPackageWriter failed: {e}"))?
    };

    for rdoc in &reversed_docs {
        let doc_part_name = unsafe {
            rdoc.doc
                .GetPartName()
                .map_err(|e| format!("doc.GetPartName failed: {e}"))?
        };
        let doc_pt = unsafe { rdoc.doc.GetPrintTicketResource().ok() };

        unsafe {
            writer
                .StartNewDocument(&doc_part_name, doc_pt.as_ref(), None, None, None)
                .map_err(|e| format!("StartNewDocument failed: {e}"))?;
        }

        for page_ref in &rdoc.pages {
            let page: IXpsOMPage = unsafe {
                page_ref
                    .GetPage()
                    .map_err(|e| format!("page_ref.GetPage failed: {e}"))?
            };
            let dims: XPS_SIZE = unsafe {
                page.GetPageDimensions()
                    .map_err(|e| format!("page.GetPageDimensions failed: {e}"))?
            };
            let page_pt = unsafe { page_ref.GetPrintTicketResource().ok() };

            unsafe {
                writer
                    .AddPage(&page, &dims, None, None, page_pt.as_ref(), None)
                    .map_err(|e| format!("writer.AddPage failed: {e}"))?;
            }
        }
    }

    unsafe {
        writer
            .Close()
            .map_err(|e| format!("writer.Close failed: {e}"))?;
    }

    Ok(())
}

fn select_target_guid(pkg_target: &IPrintDocumentPackageTarget) -> Result<GUID, String> {
    let mut count: u32 = 0;
    let mut guids_ptr: *mut GUID = std::ptr::null_mut();
    unsafe {
        pkg_target
            .GetPackageTargetTypes(&mut count, &mut guids_ptr)
            .map_err(|e| format!("GetPackageTargetTypes failed: {e}"))?;
    }

    let mut chosen = ID_DOCUMENTPACKAGETARGET_MSXPS;
    if !guids_ptr.is_null() && count > 0 {
        let guids = unsafe { std::slice::from_raw_parts(guids_ptr, count as usize) };
        if guids.contains(&ID_DOCUMENTPACKAGETARGET_OPENXPS) {
            chosen = ID_DOCUMENTPACKAGETARGET_OPENXPS;
        } else if guids.contains(&ID_DOCUMENTPACKAGETARGET_MSXPS) {
            chosen = ID_DOCUMENTPACKAGETARGET_MSXPS;
        } else {
            chosen = guids[0];
        }
        unsafe {
            CoTaskMemFree(Some(guids_ptr as *const core::ffi::c_void));
        }
    }

    Ok(chosen)
}
