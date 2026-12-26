//! Lo que un aviso de Windows quiere que pase al pulsarlo. Windows lo guarda
//! con el aviso, en su XML: una dirección que abrir ("esta captura"), o un texto
//! que entregar a su programa. Aquí solo se lee; quien lo hace es la app.
//! Nada de esto va al log: puede nombrar archivos y conversaciones.

/// Lo que dice el `<toast>` de un aviso.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Toast {
    /// `launch` es una dirección que Windows abre, y no un texto para la app.
    pub address: bool,
    pub launch: String,
}

/// `None` si no es el XML de un aviso.
pub fn read(xml: &str) -> Option<Toast> {
    let tag = opening_tag(xml, "toast")?;
    Some(Toast {
        address: attribute(tag, "activationType").is_some_and(|t| t.eq_ignore_ascii_case("protocol")),
        launch: attribute(tag, "launch").unwrap_or_default(),
    })
}

/// La clase que atiende los avisos de la app `app_id` ("Familia!App") según el
/// manifiesto de su paquete. Un paquete trae varias apps, cada una la suya.
pub fn activator(manifest: &str, app_id: &str) -> Option<String> {
    const NAME: &str = "ToastActivatorCLSID";
    let app = application(manifest, app_id)?;
    let tag = app[..app.find(NAME)?].rfind('<')?;
    attribute(&app[tag..], NAME)
}

/// Si es un programa de escritorio dentro de un paquete: lo que se le entregue
/// al abrirlo le llega como argumentos, y no como un aviso pulsado.
pub fn is_desktop(manifest: &str, app_id: &str) -> bool {
    application(manifest, app_id).is_some_and(|a| {
        ["Windows.FullTrustApplication", "packagedClassicApp", "mediumIL"]
            .iter()
            .any(|w| a.contains(w))
    })
}

/// Lo que un programa sin nada mejor pone en el identificador de sus avisos: un
/// número que Windows da a su icono junto al reloj.
pub fn tray_icon(app_id: &str) -> Option<&str> {
    app_id
        .strip_prefix("NotifyIconGeneratedAumid_")
        .filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
}

/// La página de la configuración de la que habla un aviso del propio Windows,
/// para los que no dicen qué abrir.
pub fn windows_page(app_id: &str) -> Option<&'static str> {
    const PAGES: [(&str, &str); 12] = [
        ("Windows.Defender.", "windowsdefender:"),
        ("Windows.SystemToast.SecurityAndMaintenance", "windowsdefender:"),
        ("Windows.SystemToast.AutoPlay", "ms-settings:autoplay"),
        ("Windows.SystemToast.Bth", "ms-settings:bluetooth"),
        ("Windows.SystemToast.DefaultAudioEndpoint", "ms-settings:sound"),
        ("Windows.SystemToast.Print", "ms-settings:printers"),
        ("Windows.SystemToast.StartupApp", "ms-settings:startupapps"),
        ("Windows.SystemToast.Usb", "ms-settings:usb"),
        ("Windows.SystemToast.WiFi", "ms-settings:network-wifi"),
        ("Windows.SystemToast.WindowsUpdate", "ms-settings:windowsupdate"),
        ("Windows.SystemToast.AccountHealth", "ms-settings:yourinfo"),
        ("Windows.SystemToast.", "ms-settings:notifications"),
    ];
    PAGES.iter().find(|(id, _)| starts_with(app_id, id)).map(|(_, page)| *page)
}

fn starts_with(s: &str, start: &str) -> bool {
    s.get(..start.len()).is_some_and(|p| p.eq_ignore_ascii_case(start))
}

/// El trozo de `<Application Id="…">` de esa app, con lo que lleva dentro.
fn application<'a>(manifest: &'a str, app_id: &str) -> Option<&'a str> {
    let id = app_id.rsplit_once('!')?.1;
    let mut rest = manifest;
    while let Some(tag) = opening_tag(rest, "Application") {
        let at = tag.as_ptr() as usize - rest.as_ptr() as usize;
        let body = &rest[at..];
        let end = body.find("</Application>").unwrap_or(body.len());
        if attribute(tag, "Id").as_deref() == Some(id) {
            return Some(&body[..end]);
        }
        rest = &body[end..];
    }
    None
}

/// Lo que hay entre `<name` y su `>`, sin contar los que van entre comillas.
fn opening_tag<'a>(xml: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    loop {
        let at = from + xml[from..].find('<')? + 1;
        let tag = &xml[at..];
        if let Some(comment) = tag.strip_prefix("!--") {
            from = xml.len() - comment.len() + comment.find("-->")?;
            continue;
        }
        from = at;
        let Some(rest) = tag.strip_prefix(name) else { continue };
        if !rest.starts_with(|c: char| c.is_whitespace() || c == '>' || c == '/') {
            continue;
        }
        let mut quote = None;
        let end = rest.char_indices().find(|(_, c)| match quote {
            Some(q) => {
                if *c == q {
                    quote = None;
                }
                false
            }
            None => {
                if matches!(c, '"' | '\'') {
                    quote = Some(*c);
                }
                *c == '>'
            }
        })?;
        return Some(&rest[..end.0]);
    }
}

/// El valor del atributo `name`, con sus `&amp;` ya leídos. Uno con prefijo
/// (`desktop:X`) no es `X`.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag;
    loop {
        let eq = rest.find('=')?;
        let key = rest[..eq].trim_end();
        let key = key.rsplit(|c: char| c.is_whitespace() || c == '<').next().unwrap_or(key);
        let value = rest[eq + 1..].trim_start();
        let quote = value.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let end = value[1..].find(quote)? + 1;
        if key == name {
            return Some(unescaped(&value[1..end]));
        }
        rest = &value[end + 1..];
    }
}

fn unescaped(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let read = rest.find(';').and_then(|end| Some((entity(&rest[1..end])?, end + 1)));
        match read {
            Some((c, n)) => {
                out.push(c);
                rest = &rest[n..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => {
            let n = name.strip_prefix('#')?;
            let code = match n.strip_prefix(['x', 'X']) {
                Some(hex) => u32::from_str_radix(hex, 16),
                None => n.parse(),
            };
            char::from_u32(code.ok()?)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(xml: &str) -> Option<(bool, String)> {
        read(xml).map(|t| (t.address, t.launch))
    }

    #[test]
    fn an_address_is_told_from_a_text_for_the_app() {
        let snip = r#"<?xml version="1.0"?><toast activationType="protocol" launch="ms-screensketch:edit?a=1&amp;filePath=C%3A%5Ca.png"><visual/></toast>"#;
        assert_eq!(says(snip), Some((true, "ms-screensketch:edit?a=1&filePath=C%3A%5Ca.png".into())));
        let text = "<toast\r\n  launch = '{\"id\":7,\"at\":\"a>b\"}' ><visual/></toast>";
        assert_eq!(says(text), Some((false, "{\"id\":7,\"at\":\"a>b\"}".into())));
    }

    #[test]
    fn what_is_not_there_is_empty_and_what_is_not_a_toast_is_nothing() {
        assert_eq!(says("<toast><visual/></toast>"), Some((false, String::new())));
        assert_eq!(says("<toast/>"), Some((false, String::new())));
        // El de un botón no es el del aviso.
        let button = r#"<toast><actions><action activationType="protocol" launch="x:"/></actions></toast>"#;
        assert_eq!(says(button), Some((false, String::new())));
        assert_eq!(says("<!-- <toast launch='x'> --><tile/>"), None);
        assert_eq!(says("<toaster launch='x'/>"), None);
        assert_eq!(says("<toast launch='never closed"), None);
        assert_eq!(says(""), None);
    }

    #[test]
    fn entities_are_read_once_and_a_stray_one_stays() {
        assert_eq!(unescaped("&amp;lt; &#65;&#x42; &nope; & é"), "&lt; AB &nope; & é");
    }

    #[test]
    fn each_app_of_a_package_has_its_own_class() {
        let m = r#"<Package><Applications>
            <Application Id="One" EntryPoint="Windows.FullTrustApplication"><Extensions>
              <desktop:ToastNotificationActivation ToastActivatorCLSID="1111"/></Extensions></Application>
            <Application Id="Two" EntryPoint="Two.App"><Extensions>
              <desktop:ToastNotificationActivation ToastActivatorCLSID="2222"/></Extensions></Application>
            <Application Id="Three" EntryPoint="Three.App"></Application></Applications></Package>"#;
        assert_eq!(activator(m, "Family_x!One").as_deref(), Some("1111"));
        assert_eq!(activator(m, "Family_x!Two").as_deref(), Some("2222"));
        assert_eq!(activator(m, "Family_x!Three"), None);
        assert_eq!(activator(m, "Family_x"), None);
        assert!(is_desktop(m, "Family_x!One") && !is_desktop(m, "Family_x!Two"));
    }

    #[test]
    fn a_tray_icon_gives_its_number() {
        assert_eq!(
            tray_icon("NotifyIconGeneratedAumid_1328786737633069042"),
            Some("1328786737633069042")
        );
        assert_eq!(tray_icon(r"NotifyIconGeneratedAumid_1\..\x"), None);
        assert_eq!(tray_icon("Chrome"), None);
    }

    #[test]
    fn windows_own_news_opens_its_page() {
        assert_eq!(windows_page("Windows.SystemToast.BthQuickPair"), Some("ms-settings:bluetooth"));
        assert_eq!(windows_page("windows.defender.securitycenter"), Some("windowsdefender:"));
        assert_eq!(windows_page("Windows.SystemToast.Something"), Some("ms-settings:notifications"));
        assert_eq!(windows_page("Chrome"), None);
    }
}
