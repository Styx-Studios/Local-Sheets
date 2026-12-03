//! Explorer's New › Local Sheets Spreadsheet (Windows): the MSI installs
//! `packaging/windows/new-spreadsheet.xlsx` and points the `.xlsx` ShellNew entry of the
//! `LocalSheets.Workbook` ProgId at it. Explorer copies that file as is, so it has to be a valid,
//! empty workbook this reader opens.

const TEMPLATE: &[u8] = include_bytes!("../../../packaging/windows/new-spreadsheet.xlsx");
const WXS: &str = include_str!("../../../packaging/windows/localsheets.wxs");

#[test]
fn the_new_spreadsheet_template_opens_empty() {
    let (wb, _) = localsheets_xlsx::read_xlsx(TEMPLATE).expect("the New-menu template opens");
    assert_eq!(wb.sheets.len(), 1, "the template has one sheet");
    assert_eq!(wb.sheets[0].used_range(), None, "the template's sheet is empty");
}

#[test]
fn the_template_carries_no_author_or_date() {
    let (wb, _) = localsheets_xlsx::read_xlsx(TEMPLATE).expect("the New-menu template opens");
    assert_eq!(wb.props, localsheets_model::DocProps::default(), "the template's properties are empty");
    let raw = String::from_utf8_lossy(TEMPLATE);
    for leak in ["Local Sheets User", "dcterms:created", "dcterms:modified", "lastModifiedBy"] {
        assert!(!raw.contains(leak), "the template holds {leak:?}");
    }
}

#[test]
fn the_installer_registers_the_new_menu_entry() {
    for needle in [
        r#"Key="Software\Classes\.xlsx\LocalSheets.Workbook\ShellNew" Name="FileName" Value="[#LocalSheetsNewSpreadsheet]""#,
        r#"<File Id="LocalSheetsNewSpreadsheet" Source="$(sys.SOURCEFILEDIR)new-spreadsheet.xlsx""#,
        // Explorer names the New entry after the ProgId's description.
        r#"Key="Software\Classes\LocalSheets.Workbook" Value="Local Sheets Spreadsheet""#,
    ] {
        assert!(WXS.contains(needle), "localsheets.wxs lacks {needle}");
    }
}

/// Explorer only reads the ShellNew of the extension's own class, so the installer makes
/// LocalSheets.Workbook the `.xlsx` class, saves the one it replaces and gives it back on uninstall.
#[test]
fn the_installer_takes_xlsx_and_gives_it_back() {
    for needle in [
        r#"<RegistryValue Root="HKMU" Key="Software\Classes\.xlsx" Value="LocalSheets.Workbook" Type="string" />"#,
        r#"<RegistryValue Root="HKMU" Key="Software\Anon5T4R\LocalSheets" Name="XlsxPreviousClass" Value="[XLSXPREVIOUS]" Type="string" />"#,
        r#"<Custom Action="RestoreXlsxClassMachine" After="RemoveRegistryValues""#,
        r#"<Custom Action="RestoreXlsxClassUser" After="RestoreXlsxClassMachine""#,
        r#"add &quot;HKLM\Software\Classes\.xlsx&quot; /ve /t REG_SZ /d &quot;[XLSXPREVIOUS]&quot;"#,
        r#"add &quot;HKCU\Software\Classes\.xlsx&quot; /ve /t REG_SZ /d &quot;[XLSXPREVIOUS]&quot;"#,
    ] {
        assert!(WXS.contains(needle), "localsheets.wxs lacks {needle}");
    }
    // An upgrade must never save LocalSheets.Workbook itself as the class to give back.
    assert_eq!(WXS.matches(r#"&lt;&gt; &quot;LocalSheets.Workbook&quot;"#).count(), 2, "both scopes skip their own class");
    // Restoring happens on a real uninstall only, not in the removal half of an upgrade.
    assert_eq!(WXS.matches(r#"REMOVE ~= &quot;ALL&quot; AND NOT UPGRADINGPRODUCTCODE AND XLSXPREVIOUS"#).count(), 2);
}
