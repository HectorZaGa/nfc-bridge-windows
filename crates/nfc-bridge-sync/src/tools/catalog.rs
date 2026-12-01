//! Catálogo completo de tipos NDEF para `Escribir` (26 editables en 4 categorías),
//! presets de buscadores (37), pagos (17), redes sociales (31), vídeo (4) y divisas (48),
//! además de selectores locales nativos de Windows (Wi-Fi via netsh, Bluetooth OOB y FileDialog).

use super::ndef_encoder::{NdefRecordCategory, NdefRecordType};
use crate::ui::icons::glyph;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy)]
pub struct RecordFieldDef {
    pub key: &'static str,
    pub label_es: &'static str,
    pub label_en: &'static str,
    pub placeholder_es: &'static str,
    pub placeholder_en: &'static str,
    pub multiline: bool,
    pub default_value: &'static str,
    pub options: &'static [&'static str],
}

#[derive(Debug, Clone, Copy)]
pub struct RecordTypeMeta {
    pub record_type: NdefRecordType,
    pub category: NdefRecordCategory,
    pub title_es: &'static str,
    pub title_en: &'static str,
    pub desc_es: &'static str,
    pub desc_en: &'static str,
    pub symbol: char,
    pub fields: &'static [RecordFieldDef],
}

impl RecordTypeMeta {
    pub fn title(&self, is_es: bool) -> &'static str {
        if is_es { self.title_es } else { self.title_en }
    }
    pub fn desc(&self, is_es: bool) -> &'static str {
        if is_es { self.desc_es } else { self.desc_en }
    }
}

impl RecordFieldDef {
    pub fn label(&self, is_es: bool) -> &'static str {
        if is_es { self.label_es } else { self.label_en }
    }
    pub fn placeholder(&self, is_es: bool) -> &'static str {
        if is_es { self.placeholder_es } else { self.placeholder_en }
    }
}

const fn f(
    key: &'static str,
    label_es: &'static str,
    label_en: &'static str,
    ph_es: &'static str,
    ph_en: &'static str,
) -> RecordFieldDef {
    RecordFieldDef {
        key,
        label_es,
        label_en,
        placeholder_es: ph_es,
        placeholder_en: ph_en,
        multiline: false,
        default_value: "",
        options: &[],
    }
}

const fn f_def(
    key: &'static str,
    label_es: &'static str,
    label_en: &'static str,
    ph: &'static str,
    def: &'static str,
) -> RecordFieldDef {
    RecordFieldDef {
        key,
        label_es,
        label_en,
        placeholder_es: ph,
        placeholder_en: ph,
        multiline: false,
        default_value: def,
        options: &[],
    }
}

const fn f_multi(
    key: &'static str,
    label_es: &'static str,
    label_en: &'static str,
    ph_es: &'static str,
    ph_en: &'static str,
) -> RecordFieldDef {
    RecordFieldDef {
        key,
        label_es,
        label_en,
        placeholder_es: ph_es,
        placeholder_en: ph_en,
        multiline: true,
        default_value: "",
        options: &[],
    }
}

const fn f_opts(
    key: &'static str,
    label_es: &'static str,
    label_en: &'static str,
    def: &'static str,
    options: &'static [&'static str],
) -> RecordFieldDef {
    RecordFieldDef {
        key,
        label_es,
        label_en,
        placeholder_es: "",
        placeholder_en: "",
        multiline: false,
        default_value: def,
        options,
    }
}

pub const EMERGENCY_LANGUAGES: &[&str] = &["en", "es", "fr", "de"];
pub const EMERGENCY_BLOOD_TYPES: &[&str] = &["unknown", "A+", "A-", "B+", "B-", "AB+", "AB-", "O+", "O-"];
pub const EMERGENCY_ORGAN_DONOR: &[&str] = &["unspecified", "yes", "no"];
pub const WIFI_AUTH_MODES: &[&str] = &[
    "Open",
    "WPA-Personal",
    "Shared",
    "WPA-Enterprise",
    "WPA2-Enterprise",
    "WPA2-Personal",
    "WPA/WPA2-Personal",
];
pub const WIFI_ENC_MODES: &[&str] = &["None", "WEP", "TKIP", "AES", "AES/TKIP"];
pub const PRINT3D_STANDARDS: &[&str] = &["OpenPrintTag", "OpenTag3D", "OpenSpool"];
pub const PRINT3D_MATERIALS: &[&str] = &[
    "none", "PLA", "PETG", "TPU", "ABS", "ASA", "PC", "PCTG", "PP", "PA6", "PA11", "PA12",
    "PA612", "PA66", "CPE", "TPE", "HIPS", "PHA", "PET", "PEI", "PBT", "PVB", "PVA", "PEKK",
    "PEEK", "BVOH", "TPC", "PPS", "PPSU", "PVC", "PEBA", "PVDF", "PPA", "PCL", "PES", "PMMA",
    "POM", "PPE", "PS", "PSU", "TPI", "SBS", "OBC", "EVA",
];

pub static EDITABLE_RECORD_CATALOG: &[RecordTypeMeta] = &[
    // Básicos y Web
    RecordTypeMeta {
        record_type: NdefRecordType::Text,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "Texto",
        title_en: "Text",
        desc_es: "Texto plano con código de idioma",
        desc_en: "Store plain text with a language code",
        symbol: glyph::TEXT_FIELDS,
        fields: &[
            f_def("lang", "Idioma (ISO)", "Language (ISO)", "es", "es"),
            f_multi("text", "Contenido de texto", "Text content", "Hola mundo", "Hello world"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Uri,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "URL / URI",
        title_en: "URL / URI",
        desc_es: "Abre un enlace web o URI estándar",
        desc_en: "Open a web link or standard URI",
        symbol: glyph::LINK,
        fields: &[f("url", "URL o URI", "URL or URI", "https://ejemplo.com", "https://example.com")],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::CustomUri,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "URL personalizada",
        title_en: "Custom URL",
        desc_es: "Deep link o esquema personalizado",
        desc_en: "Custom scheme link or deep link",
        symbol: glyph::PUBLIC,
        fields: &[f("url", "Esquema o enlace", "Scheme or link", "myapp://abrir/item", "myapp://open/item")],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::MultiLink,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "Multienlace",
        title_en: "Multi-link",
        desc_es: "Página con múltiples enlaces",
        desc_en: "Share a page with multiple links",
        symbol: glyph::SHARE,
        fields: &[f("url", "Enlace hub (Unit.Link / Linktree)", "Hub link (Unit.Link / Linktree)", "https://linktr.ee/usuario", "https://linktr.ee/user")],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Search,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "Buscador",
        title_en: "Search",
        desc_es: "Lanza una búsqueda en el motor elegido",
        desc_en: "Launch a search on the chosen engine",
        symbol: glyph::SEARCH,
        fields: &[
            f_def("engine", "Buscador", "Search engine", "https://... o elegir en la lupa", "google"),
            f("query", "Consulta", "Search query", "NFC Bridge", "NFC Bridge"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::PaymentLink,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "Enlace de pago",
        title_en: "Payment link",
        desc_es: "Solicita un pago con proveedor o URL",
        desc_en: "Request a payment via provider or link",
        symbol: glyph::PAYMENT,
        fields: &[
            f_def("provider", "Proveedor", "Provider", "PayPal o URL personalizada", "PayPal"),
            f("recipient", "Destinatario", "Recipient", "usuario / email / dirección", "user / email / address"),
            f("amount", "Importe", "Amount", "0.00", "0.00"),
            f_def("currency", "Divisa", "Currency", "USD", "USD"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Social,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "Redes sociales",
        title_en: "Social networks",
        desc_es: "Enlaza perfil o usuario social",
        desc_en: "Link a social profile or handle",
        symbol: glyph::GROUPS,
        fields: &[
            f("network", "Red social", "Network", "https://... o elegir en la lupa", "https://... or pick via search"),
            f("handle", "Usuario", "Username", "@usuario", "@username"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Video,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "Vídeo",
        title_en: "Video",
        desc_es: "Abre vídeo en YouTube, Vimeo o URL",
        desc_en: "Open a YouTube, Vimeo, or custom video URL",
        symbol: glyph::VIDEOCAM,
        fields: &[f("url", "Enlace de vídeo", "Video link", "https://youtu.be/...", "https://youtu.be/...")],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::FileLink,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "Archivo",
        title_en: "File",
        desc_es: "Apunta a un documento o archivo local",
        desc_en: "Point to a document or local file",
        symbol: glyph::FOLDER_OPEN,
        fields: &[f("url", "Ruta o URI de archivo", "File path / URI", "https://.../documento.pdf", "https://.../document.pdf")],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Application,
        category: NdefRecordCategory::BasicsWeb,
        title_es: "Aplicación (AAR)",
        title_en: "Application (AAR)",
        desc_es: "Abre una app Android al escanear",
        desc_en: "Launch an installed Android application",
        symbol: glyph::APPS,
        fields: &[f("package", "Package ID Android", "Android Package ID", "com.nfcbridge.lite", "com.nfcbridge.lite")],
    },
    // Comunicación
    RecordTypeMeta {
        record_type: NdefRecordType::Email,
        category: NdefRecordCategory::Communication,
        title_es: "E-mail",
        title_en: "E-mail",
        desc_es: "Prepara un correo con asunto y cuerpo",
        desc_en: "Prepare an email with subject and body",
        symbol: glyph::ALTERNATE_EMAIL,
        fields: &[
            f("to", "Destinatario", "Recipient", "correo@dominio.com", "mail@domain.com"),
            f("subject", "Asunto", "Subject", "Contacto NFC", "NFC Contact"),
            f_multi("body", "Mensaje", "Message", "", ""),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Vcard,
        category: NdefRecordCategory::Communication,
        title_es: "Contacto (vCard)",
        title_en: "Contact (vCard)",
        desc_es: "Comparte una tarjeta de contacto completa",
        desc_en: "Share a full contact card",
        symbol: glyph::CONTACTS,
        fields: &[
            f("name", "Nombre completo", "Full name", "Alex Pérez", "Alex Smith"),
            f("org", "Empresa / Organización", "Company / Organization", "", ""),
            f("phone", "Teléfono", "Phone", "+51 999 000 111", "+1 555 010 999"),
            f("email", "Correo", "Email", "alex@ejemplo.com", "alex@example.com"),
            f("address", "Dirección", "Address", "", ""),
            f("website", "Sitio web", "Website", "", ""),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Phone,
        category: NdefRecordCategory::Communication,
        title_es: "Teléfono",
        title_en: "Phone number",
        desc_es: "Marca un número telefónico al leer",
        desc_en: "Dial a phone number on scan",
        symbol: glyph::PHONE,
        fields: &[f("phone", "Teléfono", "Phone", "+51999000111", "+1555010999")],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Sms,
        category: NdefRecordCategory::Communication,
        title_es: "SMS",
        title_en: "SMS",
        desc_es: "Redacta un SMS prellenado",
        desc_en: "Compose a pre-filled SMS message",
        symbol: glyph::SMS,
        fields: &[
            f("phone", "Teléfono", "Phone", "+51999000111", "+1555010999"),
            f_multi("message", "Mensaje", "Message", "Hola desde NFC", "Hello from NFC"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Emergency,
        category: NdefRecordCategory::Communication,
        title_es: "Emergencia (ICE)",
        title_en: "Emergency information",
        desc_es: "Ficha médica y contacto de emergencia",
        desc_en: "Display medical info and ICE contact",
        symbol: glyph::MEDICAL_SERVICES,
        fields: &[
            f_opts("lang", "Idioma", "Language", "en", EMERGENCY_LANGUAGES),
            f("name", "Nombre completo", "Full name", "", ""),
            f("birthDate", "Fecha nacimiento", "Birth date", "AAAA-MM-DD", "YYYY-MM-DD"),
            f("address", "Dirección", "Address", "", ""),
            f_multi("allergies", "Alergias y condiciones", "Allergies and conditions", "", ""),
            f_opts("bloodType", "Grupo sanguíneo", "Blood type", "unknown", EMERGENCY_BLOOD_TYPES),
            f_opts("organDonor", "Donante de órganos", "Organ donor", "unspecified", EMERGENCY_ORGAN_DONOR),
            f_multi("notes", "Información adicional", "Additional info", "", ""),
            f("contactName", "Contacto ICE", "Contact name", "", ""),
            f("contactPhone", "Tel. ICE", "Contact tel", "", ""),
        ],
    },
    // Geolocalización
    RecordTypeMeta {
        record_type: NdefRecordType::Location,
        category: NdefRecordCategory::Geolocation,
        title_es: "Ubicación",
        title_en: "Location",
        desc_es: "Abre coordenadas GPS en mapas",
        desc_en: "Open GPS coordinates on maps",
        symbol: glyph::LOCATION_ON,
        fields: &[
            f("lat", "Latitud", "Latitude", "-12.0464", "-12.0464"),
            f("lon", "Longitud", "Longitude", "-77.0428", "-77.0428"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::CustomLocation,
        category: NdefRecordCategory::Geolocation,
        title_es: "Ubicación personalizada",
        title_en: "Custom location",
        desc_es: "Coordenadas GPS con etiqueta",
        desc_en: "GPS coordinates with a custom label",
        symbol: glyph::GLOBE_LOCATION_PIN,
        fields: &[
            f("label", "Nombre del lugar", "Location name", "", ""),
            f("lat", "Latitud", "Latitude", "-12.0464", "-12.0464"),
            f("lon", "Longitud", "Longitude", "-77.0428", "-77.0428"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Address,
        category: NdefRecordCategory::Geolocation,
        title_es: "Dirección",
        title_en: "Address",
        desc_es: "Busca una dirección postal en mapas",
        desc_en: "Search a postal address on maps",
        symbol: glyph::FLAG,
        fields: &[f("address", "Dirección postal", "Postal address", "Av. Principal 123", "123 Main St")],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::DestinationAddress,
        category: NdefRecordCategory::Geolocation,
        title_es: "Dirección de destino",
        title_en: "Destination address (Maps)",
        desc_es: "Inicia navegación GPS hacia destino",
        desc_en: "Start GPS navigation toward a destination",
        symbol: glyph::DIRECTIONS,
        fields: &[f("address", "Destino o coordenadas", "Destination or coordinates", "Aeropuerto", "Central Airport")],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::ProximitySearch,
        category: NdefRecordCategory::Geolocation,
        title_es: "Búsqueda cercana",
        title_en: "Proximity search",
        desc_es: "Busca lugares cercanos a coordenadas",
        desc_en: "Find nearby places from coordinates",
        symbol: glyph::MAP,
        fields: &[
            f("query", "Búsqueda", "Search query", "Cafetería", "Coffee shop"),
            f("lat", "Latitud (opcional)", "Latitude (optional)", "", ""),
            f("lon", "Longitud (opcional)", "Longitude (optional)", "", ""),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::StreetView,
        category: NdefRecordCategory::Geolocation,
        title_es: "Street View",
        title_en: "Street View",
        desc_es: "Vista panorámica en Google Street View",
        desc_en: "Open street imagery in Google Street View",
        symbol: glyph::STREETVIEW,
        fields: &[
            f("lat", "Latitud", "Latitude", "-12.0464", "-12.0464"),
            f("lon", "Longitud", "Longitude", "-77.0428", "-77.0428"),
        ],
    },
    // Conectividad y Técnicos
    RecordTypeMeta {
        record_type: NdefRecordType::BluetoothOob,
        category: NdefRecordCategory::ConnectivityTech,
        title_es: "Bluetooth (OOB)",
        title_en: "Bluetooth (OOB)",
        desc_es: "Vinculación rápida por dirección MAC",
        desc_en: "Fast Bluetooth pairing via MAC address",
        symbol: glyph::BLUETOOTH,
        fields: &[
            f("mac", "Dirección MAC", "MAC address", "AA:BB:CC:DD:EE:FF", "AA:BB:CC:DD:EE:FF"),
            f("name", "Nombre del dispositivo", "Device name", "Altavoz NFC", "NFC Speaker"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::WifiWsc,
        category: NdefRecordCategory::ConnectivityTech,
        title_es: "Red Wi-Fi (WSC)",
        title_en: "Wi-Fi network (WSC)",
        desc_es: "Comparte credenciales de red Wi-Fi",
        desc_en: "Share credentials to connect to Wi-Fi",
        symbol: glyph::WIFI,
        fields: &[
            f_opts("auth", "Autenticación", "Authentication", "WPA/WPA2-Personal", WIFI_AUTH_MODES),
            f_opts("enc", "Cifrado", "Encryption", "AES/TKIP", WIFI_ENC_MODES),
            f("ssid", "SSID", "SSID", "MiWiFi", "MyWiFi"),
            f("password", "Contraseña", "Password", "", ""),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::Print3dFilament,
        category: NdefRecordCategory::ConnectivityTech,
        title_es: "Impresión 3D (Filamento)",
        title_en: "3D Print (Filament)",
        desc_es: "Perfil OpenPrintTag de bobina y temperaturas",
        desc_en: "OpenPrintTag filament profile and temperatures",
        symbol: glyph::VIEW_IN_AR,
        fields: &[
            f_opts("standard", "Estándar", "Standard", "OpenPrintTag", PRINT3D_STANDARDS),
            f_opts("materialType", "Tipo", "Type", "none", PRINT3D_MATERIALS),
            f("material", "Nombre material", "Material name", "PLA Negro", "PLA Black"),
            f("brand", "Marca", "Brand", "Fabricante", "Brand name"),
            f("colorHex", "Color HEX", "Color HEX", "FF8800", "FF8800"),
            f("nozzleTemp", "Boquilla (min °C)", "Nozzle (min °C)", "190", "190"),
            f("nozzleTempMax", "Boquilla (max °C)", "Nozzle (max °C)", "230", "230"),
            f("bedTemp", "Cama (min °C)", "Bed (min °C)", "55", "55"),
            f("bedTempMax", "Cama (max °C)", "Bed (max °C)", "65", "65"),
            f("diameter", "Diámetro (mm)", "Diameter (mm)", "1.75", "1.75"),
            f("density", "Densidad (g/cm³)", "Density (g/cm³)", "1.24", "1.24"),
            f("weight", "Peso neto (g)", "Filament weight (g)", "1000", "1000"),
            f("color2Hex", "Color 2 HEX", "Color 2", "", ""),
            f("color3Hex", "Color 3 HEX", "Color 3", "", ""),
            f("color4Hex", "Color 4 HEX", "Color 4", "", ""),
            f("ral", "RAL", "RAL", "", ""),
            f("preheatTemp", "Precalentamiento (°C)", "Preheat (°C)", "", ""),
            f("chamberTemp", "Cámara objetivo (°C)", "Chamber (°C)", "", ""),
            f("dryingTemp", "Secado (°C)", "Drying (°C)", "", ""),
            f("dryingTime", "Tiempo secado (min)", "Drying time (min)", "", ""),
            f("minNozzleDiameter", "Boquilla mín (mm)", "Min nozzle (mm)", "", ""),
            f("tdHueForge", "TD (HueForge)", "TD (HueForge)", "", ""),
            f("shoreA", "Shore A", "Shore A", "", ""),
            f("shoreD", "Shore D", "Shore D", "", ""),
            f("measuredWeight", "Peso medido (g)", "Measured weight (g)", "", ""),
            f("emptySpoolWeight", "Bobina vacía (g)", "Empty spool (g)", "", ""),
            f("nominalLength", "Longitud nominal (m)", "Nominal length (m)", "", ""),
            f("measuredLength", "Longitud medida (m)", "Measured length (m)", "", ""),
            f("coreDiameter", "Diámetro núcleo (mm)", "Core Ø (mm)", "", ""),
            f("spoolWidth", "Ancho bobina (mm)", "Spool width (mm)", "", ""),
            f("outerDiameter", "Diámetro exterior (mm)", "Outer Ø (mm)", "", ""),
            f("hubDiameter", "Orificio central (mm)", "Hub Ø (mm)", "", ""),
            f("tags", "Etiquetas", "Tags", "", ""),
            f("certifications", "Certificaciones", "Certifications", "", ""),
            f("abbreviation", "Abreviatura", "Abbreviation", "PLA-CF", "PLA-CF"),
            f("country", "País (ISO)", "Country (ISO)", "FR", "FR"),
            f("gtin", "GTIN", "GTIN", "", ""),
            f("unitId", "Unit ID", "Unit ID", "", ""),
            f("productId", "Product ID", "Product ID", "", ""),
            f("materialId", "Material ID", "Material ID", "", ""),
            f("manufactureDate", "Fecha fabricación", "Manufacture date", "AAAA-MM-DD", "YYYY-MM-DD"),
            f("expirationDate", "Fecha caducidad", "Expiration date", "AAAA-MM-DD", "YYYY-MM-DD"),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::MimeCustom,
        category: NdefRecordCategory::ConnectivityTech,
        title_es: "Datos MIME",
        title_en: "Custom MIME data",
        desc_es: "Guarda datos arbitrarios con tipo MIME",
        desc_en: "Store arbitrary data with a MIME type",
        symbol: glyph::DESCRIPTION,
        fields: &[
            f_def("mime", "Tipo MIME", "MIME type", "application/json", "text/plain"),
            f_multi("data", "Contenido", "Content", "", ""),
        ],
    },
    RecordTypeMeta {
        record_type: NdefRecordType::ExternalType,
        category: NdefRecordCategory::ConnectivityTech,
        title_es: "Tipo externo (TNF 4)",
        title_en: "External type (TNF 4)",
        desc_es: "Payload personalizado de dominio externo",
        desc_en: "Custom payload for an external domain",
        symbol: glyph::CODE,
        fields: &[
            f_def("domainType", "Dominio:tipo", "Domain:type", "nfcbridge.com:tag", "nfcbridge.com:tag"),
            f_multi("data", "Payload", "Payload", "", ""),
        ],
    },
];

pub fn meta_for_type(t: NdefRecordType) -> &'static RecordTypeMeta {
    EDITABLE_RECORD_CATALOG
        .iter()
        .find(|m| m.record_type == t)
        .unwrap_or(&EDITABLE_RECORD_CATALOG[0])
}

pub fn picker_symbol_for_type(t: NdefRecordType) -> Option<char> {
    match t {
        NdefRecordType::WifiWsc => Some(glyph::WIFI_FIND),
        NdefRecordType::BluetoothOob => Some(glyph::BLUETOOTH_SEARCHING),
        NdefRecordType::Application => Some(glyph::SEARCH),
        NdefRecordType::Phone
        | NdefRecordType::Sms
        | NdefRecordType::Vcard
        | NdefRecordType::Emergency
        | NdefRecordType::Email => Some(glyph::PERSON_SEARCH),
        NdefRecordType::FileLink => Some(glyph::DOCUMENT_SEARCH),
        NdefRecordType::Search => Some(glyph::TRAVEL_EXPLORE),
        NdefRecordType::Social => Some(glyph::GROUP_SEARCH),
        NdefRecordType::Video => Some(glyph::VIDEO_SEARCH),
        NdefRecordType::PaymentLink => Some(glyph::DATABASE_SEARCH),
        _ => None,
    }
}

pub fn has_picker(t: NdefRecordType) -> bool {
    picker_symbol_for_type(t).is_some()
}

pub struct FilamentTagCategory {
    pub id: &'static str,
    pub title_es: &'static str,
    pub title_en: &'static str,
    pub tags: &'static [&'static str],
}

impl FilamentTagCategory {
    pub fn title(&self, is_es: bool) -> &'static str {
        if is_es { self.title_es } else { self.title_en }
    }
}

pub static OPEN_PRINT_TAG_CATEGORIES: &[FilamentTagCategory] = &[
    FilamentTagCategory {
        id: "biological",
        title_es: "Propiedades biológicas y seguridad",
        title_en: "Biological & Safety",
        tags: &[
            "Filtration recommended",
            "Biocompatible",
            "Home compostable",
            "Industrially compostable",
            "Bio-based",
            "Antibacterial",
            "Air filtering",
        ],
    },
    FilamentTagCategory {
        id: "physical",
        title_es: "Propiedades físicas",
        title_en: "Physical Properties",
        tags: &[
            "Abrasive",
            "Foaming",
            "Castable",
            "Self-extinguishing",
            "Paramagnetic",
            "Radiation shielding",
            "High temperature",
            "High speed",
            "UV resistant",
        ],
    },
    FilamentTagCategory {
        id: "electrical",
        title_es: "Propiedades eléctricas",
        title_en: "Electrical Properties",
        tags: &["ESD safe", "Conductive", "EMI shielding"],
    },
    FilamentTagCategory {
        id: "chemical",
        title_es: "Química y solubilidad",
        title_en: "Chemical & Solubility",
        tags: &[
            "Blend",
            "Water soluble",
            "IPA soluble",
            "Limonene soluble",
            "Acetone soluble",
            "Low outgassing",
        ],
    },
    FilamentTagCategory {
        id: "visual",
        title_es: "Efectos visuales y acabado",
        title_en: "Visual & Finish",
        tags: &[
            "Matte",
            "Silk",
            "Translucent",
            "Transparent",
            "Without pigments",
            "Iridescent",
            "Pearlescent",
            "Glitter",
            "Glow in the dark",
            "Neon",
            "Illuminescent color change",
            "Temperature color change",
            "Gradual color change",
            "Coextruded",
        ],
    },
    FilamentTagCategory {
        id: "additives_organic",
        title_es: "Aditivos orgánicos",
        title_en: "Organic Additives",
        tags: &[
            "Contains organic material",
            "Contains cork",
            "Contains wax",
            "Contains wood",
            "Contains algae",
            "Contains bamboo",
            "Contains pine",
        ],
    },
    FilamentTagCategory {
        id: "additives_metal",
        title_es: "Aditivos metálicos",
        title_en: "Metal Additives",
        tags: &[
            "Contains metal",
            "Contains bronze",
            "Contains iron",
            "Contains steel",
            "Contains silver",
            "Contains copper",
            "Contains aluminium",
            "Contains brass",
            "Contains tungsten",
        ],
    },
    FilamentTagCategory {
        id: "additives_other",
        title_es: "Aditivos técnicos y fibras",
        title_en: "Fibers & Technical Additives",
        tags: &[
            "Contains carbon",
            "Contains carbon fiber",
            "Contains carbon nano tubes",
            "Contains graphene",
            "Contains glass",
            "Contains glass fiber",
            "Contains Kevlar",
            "Contains PTFE",
            "Contains stone",
            "Contains magnetite",
            "Contains ceramic",
            "Contains boron carbide",
        ],
    },
    FilamentTagCategory {
        id: "imitation",
        title_es: "Imitaciones",
        title_en: "Imitations",
        tags: &["Imitates wood", "Imitates metal", "Imitates marble", "Imitates stone"],
    },
    FilamentTagCategory {
        id: "other",
        title_es: "Otros",
        title_en: "Other",
        tags: &["Lithophane", "Recycled", "Limited edition"],
    },
];

pub static OPEN_PRINT_TAG_CERTS: &[&str] = &["UL 2818", "UL 94 V0", "UL 2904"];

#[derive(Debug, Clone, Copy)]
pub struct CatalogPreset {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub prefix_or_value: &'static str,
    pub is_custom: bool,
}

pub static SOCIAL_PRESETS: &[CatalogPreset] = &[
    CatalogPreset { id: "custom", name: "Personalizado", subtitle: "Ingresa red o URL base manualmente", prefix_or_value: "", is_custom: true },
    CatalogPreset { id: "bluesky", name: "Bluesky", subtitle: "bsky.app", prefix_or_value: "https://bsky.app/profile/", is_custom: false },
    CatalogPreset { id: "deviantart", name: "DeviantArt", subtitle: "deviantart.com", prefix_or_value: "https://www.deviantart.com/", is_custom: false },
    CatalogPreset { id: "dribbble", name: "Dribbble", subtitle: "dribbble.com", prefix_or_value: "https://dribbble.com/", is_custom: false },
    CatalogPreset { id: "facebook", name: "Facebook", subtitle: "facebook.com", prefix_or_value: "https://www.facebook.com/", is_custom: false },
    CatalogPreset { id: "flickr", name: "Flickr", subtitle: "flickr.com", prefix_or_value: "https://www.flickr.com/people/", is_custom: false },
    CatalogPreset { id: "github", name: "GitHub", subtitle: "github.com", prefix_or_value: "https://github.com/", is_custom: false },
    CatalogPreset { id: "icq", name: "ICQ", subtitle: "icq.com", prefix_or_value: "https://icq.com/people/", is_custom: false },
    CatalogPreset { id: "instagram", name: "Instagram", subtitle: "instagram.com", prefix_or_value: "https://www.instagram.com/", is_custom: false },
    CatalogPreset { id: "line", name: "Line", subtitle: "line.me", prefix_or_value: "https://line.me/R/ti/p/", is_custom: false },
    CatalogPreset { id: "linkedin", name: "Linkedin", subtitle: "linkedin.com", prefix_or_value: "https://www.linkedin.com/in/", is_custom: false },
    CatalogPreset { id: "mastodon", name: "Mastodon", subtitle: "mastodon.social", prefix_or_value: "https://mastodon.social/@", is_custom: false },
    CatalogPreset { id: "medium", name: "Medium", subtitle: "medium.com", prefix_or_value: "https://medium.com/@", is_custom: false },
    CatalogPreset { id: "pinterest", name: "Pinterest", subtitle: "pinterest.com", prefix_or_value: "https://www.pinterest.com/", is_custom: false },
    CatalogPreset { id: "reddit", name: "Reddit", subtitle: "reddit.com", prefix_or_value: "https://www.reddit.com/user/", is_custom: false },
    CatalogPreset { id: "skype", name: "Skype", subtitle: "skype.com", prefix_or_value: "https://join.skype.com/invite/", is_custom: false },
    CatalogPreset { id: "slack", name: "Slack", subtitle: "slack.com", prefix_or_value: "https://slack.com/", is_custom: false },
    CatalogPreset { id: "snapchat", name: "Snapchat", subtitle: "snapchat.com", prefix_or_value: "https://www.snapchat.com/add/", is_custom: false },
    CatalogPreset { id: "soundcloud", name: "Soundcloud", subtitle: "soundcloud.com", prefix_or_value: "https://soundcloud.com/", is_custom: false },
    CatalogPreset { id: "steam", name: "Steam", subtitle: "steamcommunity.com", prefix_or_value: "https://steamcommunity.com/id/", is_custom: false },
    CatalogPreset { id: "telegram", name: "Telegram", subtitle: "telegram.org", prefix_or_value: "https://t.me/", is_custom: false },
    CatalogPreset { id: "threads", name: "Threads", subtitle: "threads.net", prefix_or_value: "https://www.threads.net/@", is_custom: false },
    CatalogPreset { id: "tiktok", name: "TikTok", subtitle: "tiktok.com", prefix_or_value: "https://www.tiktok.com/@", is_custom: false },
    CatalogPreset { id: "tumblr", name: "Tumblr", subtitle: "tumblr.com", prefix_or_value: "https://www.tumblr.com/", is_custom: false },
    CatalogPreset { id: "twitch", name: "Twitch", subtitle: "twitch.tv", prefix_or_value: "https://www.twitch.tv/", is_custom: false },
    CatalogPreset { id: "unitlink", name: "Unit.Link", subtitle: "unit.link", prefix_or_value: "https://unit.link/", is_custom: false },
    CatalogPreset { id: "vk", name: "Vk", subtitle: "vk.com", prefix_or_value: "https://vk.com/", is_custom: false },
    CatalogPreset { id: "wechat", name: "WeChat", subtitle: "wechat.com", prefix_or_value: "https://wechat.com/", is_custom: false },
    CatalogPreset { id: "whatsapp", name: "WhatsApp", subtitle: "whatsapp.com", prefix_or_value: "https://wa.me/", is_custom: false },
    CatalogPreset { id: "x", name: "X", subtitle: "x.com", prefix_or_value: "https://x.com/", is_custom: false },
    CatalogPreset { id: "youtube", name: "YouTube", subtitle: "youtube.com", prefix_or_value: "https://www.youtube.com/@", is_custom: false },
];

pub static SEARCH_PRESETS: &[CatalogPreset] = &[
    CatalogPreset { id: "custom", name: "Personalizado", subtitle: "URL o motor manual", prefix_or_value: "", is_custom: true },
    CatalogPreset { id: "amazon", name: "Amazon", subtitle: "amazon.com", prefix_or_value: "amazon", is_custom: false },
    CatalogPreset { id: "aol", name: "AOL", subtitle: "search.aol.com", prefix_or_value: "aol", is_custom: false },
    CatalogPreset { id: "archive", name: "Archive", subtitle: "archive.org", prefix_or_value: "archive", is_custom: false },
    CatalogPreset { id: "ask", name: "Ask", subtitle: "ask.com", prefix_or_value: "ask", is_custom: false },
    CatalogPreset { id: "baidu", name: "Baidu", subtitle: "baidu.com", prefix_or_value: "baidu", is_custom: false },
    CatalogPreset { id: "bing", name: "Bing", subtitle: "bing.com", prefix_or_value: "bing", is_custom: false },
    CatalogPreset { id: "boardreader", name: "Boardreader", subtitle: "boardreader.com", prefix_or_value: "boardreader", is_custom: false },
    CatalogPreset { id: "dogpile", name: "Dogpile", subtitle: "dogpile.com", prefix_or_value: "dogpile", is_custom: false },
    CatalogPreset { id: "duckduckgo", name: "DuckDuckGo", subtitle: "duckduckgo.com", prefix_or_value: "duckduckgo", is_custom: false },
    CatalogPreset { id: "ebay", name: "eBay", subtitle: "ebay.com", prefix_or_value: "ebay", is_custom: false },
    CatalogPreset { id: "ecosia", name: "Ecosia", subtitle: "ecosia.org", prefix_or_value: "ecosia", is_custom: false },
    CatalogPreset { id: "ekoru", name: "Ekoru", subtitle: "ekoru.org", prefix_or_value: "ekoru", is_custom: false },
    CatalogPreset { id: "excite", name: "Excite", subtitle: "excite.com", prefix_or_value: "excite", is_custom: false },
    CatalogPreset { id: "github", name: "GitHub", subtitle: "github.com", prefix_or_value: "github", is_custom: false },
    CatalogPreset { id: "gmx", name: "GMX", subtitle: "suche.gmx.net", prefix_or_value: "gmx", is_custom: false },
    CatalogPreset { id: "google", name: "Google", subtitle: "google.com", prefix_or_value: "google", is_custom: false },
    CatalogPreset { id: "google_images", name: "Google Images", subtitle: "images.google.com", prefix_or_value: "google_images", is_custom: false },
    CatalogPreset { id: "google_news", name: "Google News", subtitle: "news.google.com", prefix_or_value: "google_news", is_custom: false },
    CatalogPreset { id: "google_videos", name: "Google Videos", subtitle: "video.google.com", prefix_or_value: "google_videos", is_custom: false },
    CatalogPreset { id: "imdb", name: "IMDb", subtitle: "imdb.com", prefix_or_value: "imdb", is_custom: false },
    CatalogPreset { id: "lycos", name: "Lycos", subtitle: "search.lycos.com", prefix_or_value: "lycos", is_custom: false },
    CatalogPreset { id: "naver", name: "Naver", subtitle: "search.naver.com", prefix_or_value: "naver", is_custom: false },
    CatalogPreset { id: "qwant", name: "Qwant", subtitle: "qwant.com", prefix_or_value: "qwant", is_custom: false },
    CatalogPreset { id: "reddit", name: "Reddit", subtitle: "reddit.com", prefix_or_value: "reddit", is_custom: false },
    CatalogPreset { id: "seznam", name: "Seznam", subtitle: "search.seznam.cz", prefix_or_value: "seznam", is_custom: false },
    CatalogPreset { id: "slideshare", name: "Slideshare", subtitle: "slideshare.net", prefix_or_value: "slideshare", is_custom: false },
    CatalogPreset { id: "so", name: "So", subtitle: "so.com", prefix_or_value: "so", is_custom: false },
    CatalogPreset { id: "sogou", name: "Sogou", subtitle: "sogou.com", prefix_or_value: "sogou", is_custom: false },
    CatalogPreset { id: "steam", name: "Steam", subtitle: "store.steampowered.com", prefix_or_value: "steam", is_custom: false },
    CatalogPreset { id: "swisscows", name: "Swisscows", subtitle: "swisscows.com", prefix_or_value: "swisscows", is_custom: false },
    CatalogPreset { id: "wikipedia", name: "Wikipedia", subtitle: "wikipedia.org", prefix_or_value: "wikipedia", is_custom: false },
    CatalogPreset { id: "wolframalpha", name: "Wolframalpha", subtitle: "wolframalpha.com", prefix_or_value: "wolframalpha", is_custom: false },
    CatalogPreset { id: "x", name: "X", subtitle: "x.com", prefix_or_value: "x", is_custom: false },
    CatalogPreset { id: "yahoo", name: "Yahoo", subtitle: "search.yahoo.com", prefix_or_value: "yahoo", is_custom: false },
    CatalogPreset { id: "yandex", name: "Yandex", subtitle: "yandex.com", prefix_or_value: "yandex", is_custom: false },
    CatalogPreset { id: "youtube", name: "YouTube", subtitle: "youtube.com", prefix_or_value: "youtube", is_custom: false },
];

pub static PAYMENT_PRESETS: &[CatalogPreset] = &[
    CatalogPreset { id: "custom", name: "Personalizado", subtitle: "Proveedor o URL manual", prefix_or_value: "", is_custom: true },
    CatalogPreset { id: "paypal", name: "PayPal", subtitle: "paypal.com", prefix_or_value: "PayPal", is_custom: false },
    CatalogPreset { id: "venmo", name: "Venmo", subtitle: "venmo.com", prefix_or_value: "Venmo", is_custom: false },
    CatalogPreset { id: "cashapp", name: "Cash App", subtitle: "cash.app", prefix_or_value: "Cash App", is_custom: false },
    CatalogPreset { id: "revolut", name: "Revolut", subtitle: "revolut.com", prefix_or_value: "Revolut", is_custom: false },
    CatalogPreset { id: "wise", name: "Wise", subtitle: "wise.com", prefix_or_value: "Wise", is_custom: false },
    CatalogPreset { id: "monzo", name: "Monzo", subtitle: "monzo.com", prefix_or_value: "Monzo", is_custom: false },
    CatalogPreset { id: "lydia", name: "Lydia", subtitle: "lydia-app.com", prefix_or_value: "Lydia", is_custom: false },
    CatalogPreset { id: "kofi", name: "Ko-fi", subtitle: "ko-fi.com", prefix_or_value: "Ko-fi", is_custom: false },
    CatalogPreset { id: "buymeacoffee", name: "Buy Me a Coffee", subtitle: "buymeacoffee.com", prefix_or_value: "Buy Me a Coffee", is_custom: false },
    CatalogPreset { id: "liberapay", name: "Liberapay", subtitle: "liberapay.com", prefix_or_value: "Liberapay", is_custom: false },
    CatalogPreset { id: "patreon", name: "Patreon", subtitle: "patreon.com", prefix_or_value: "Patreon", is_custom: false },
    CatalogPreset { id: "tipeee", name: "Tipeee", subtitle: "tipeee.com", prefix_or_value: "Tipeee", is_custom: false },
    CatalogPreset { id: "github_sponsors", name: "GitHub Sponsors", subtitle: "github.com/sponsors", prefix_or_value: "GitHub Sponsors", is_custom: false },
    CatalogPreset { id: "bitcoin", name: "Bitcoin", subtitle: "bitcoin:", prefix_or_value: "Bitcoin", is_custom: false },
    CatalogPreset { id: "ethereum", name: "Ethereum", subtitle: "ethereum:", prefix_or_value: "Ethereum", is_custom: false },
    CatalogPreset { id: "lightning", name: "Lightning", subtitle: "lightning:", prefix_or_value: "Lightning", is_custom: false },
];

pub static VIDEO_PRESETS: &[CatalogPreset] = &[
    CatalogPreset { id: "custom", name: "Personalizado", subtitle: "Enlace completo personalizado", prefix_or_value: "", is_custom: true },
    CatalogPreset { id: "youtube", name: "YouTube", subtitle: "youtube.com", prefix_or_value: "https://youtu.be/", is_custom: false },
    CatalogPreset { id: "vimeo", name: "Vimeo", subtitle: "vimeo.com", prefix_or_value: "https://vimeo.com/", is_custom: false },
    CatalogPreset { id: "dailymotion", name: "Dailymotion", subtitle: "dailymotion.com", prefix_or_value: "https://dai.ly/", is_custom: false },
];

pub static CURRENCY_CODES: &[&str] = &[
    "USD", "EUR", "PEN", "GBP", "JPY", "MXN", "COP", "CLP", "ARS", "BRL", "CAD", "AUD",
    "CHF", "CNY", "KRW", "INR", "BOB", "UYU", "PYG", "DOP", "CRC", "GTQ", "HNL", "NIO",
    "PAB", "VES", "SEK", "NOK", "DKK", "PLN", "CZK", "HUF", "RON", "TRY", "RUB", "ZAR",
    "AED", "SAR", "ILS", "SGD", "HKD", "TWD", "THB", "PHP", "IDR", "MYR", "NZD",
];

#[derive(Debug, Clone, Copy)]
pub struct CurrencyPresetInfo {
    pub code: &'static str,
    pub name_es: &'static str,
    pub name_en: &'static str,
    pub country_es: &'static str,
    pub country_en: &'static str,
}

impl CurrencyPresetInfo {
    pub fn name(&self, is_es: bool) -> &'static str {
        if is_es { self.name_es } else { self.name_en }
    }
    pub fn country(&self, is_es: bool) -> &'static str {
        if is_es { self.country_es } else { self.country_en }
    }
}

pub static CURRENCY_META: &[CurrencyPresetInfo] = &[
    CurrencyPresetInfo { code: "USD", name_es: "Dólar estadounidense", name_en: "US Dollar", country_es: "Estados Unidos", country_en: "United States" },
    CurrencyPresetInfo { code: "EUR", name_es: "Euro", name_en: "Euro", country_es: "Unión Europea", country_en: "European Union" },
    CurrencyPresetInfo { code: "PEN", name_es: "Sol peruano", name_en: "Peruvian Sol", country_es: "Perú", country_en: "Peru" },
    CurrencyPresetInfo { code: "GBP", name_es: "Libra esterlina", name_en: "British Pound", country_es: "Reino Unido", country_en: "United Kingdom" },
    CurrencyPresetInfo { code: "JPY", name_es: "Yen japonés", name_en: "Japanese Yen", country_es: "Japón", country_en: "Japan" },
    CurrencyPresetInfo { code: "MXN", name_es: "Peso mexicano", name_en: "Mexican Peso", country_es: "México", country_en: "Mexico" },
    CurrencyPresetInfo { code: "COP", name_es: "Peso colombiano", name_en: "Colombian Peso", country_es: "Colombia", country_en: "Colombia" },
    CurrencyPresetInfo { code: "CLP", name_es: "Peso chileno", name_en: "Chilean Peso", country_es: "Chile", country_en: "Chile" },
    CurrencyPresetInfo { code: "ARS", name_es: "Peso argentino", name_en: "Argentine Peso", country_es: "Argentina", country_en: "Argentina" },
    CurrencyPresetInfo { code: "BRL", name_es: "Real brasileño", name_en: "Brazilian Real", country_es: "Brasil", country_en: "Brazil" },
    CurrencyPresetInfo { code: "CAD", name_es: "Dólar canadiense", name_en: "Canadian Dollar", country_es: "Canadá", country_en: "Canada" },
    CurrencyPresetInfo { code: "AUD", name_es: "Dólar australiano", name_en: "Australian Dollar", country_es: "Australia", country_en: "Australia" },
    CurrencyPresetInfo { code: "CHF", name_es: "Franco suizo", name_en: "Swiss Franc", country_es: "Suiza", country_en: "Switzerland" },
    CurrencyPresetInfo { code: "CNY", name_es: "Yuan chino", name_en: "Chinese Yuan", country_es: "China", country_en: "China" },
    CurrencyPresetInfo { code: "KRW", name_es: "Won surcoreano", name_en: "South Korean Won", country_es: "Corea del Sur", country_en: "South Korea" },
    CurrencyPresetInfo { code: "INR", name_es: "Rupia india", name_en: "Indian Rupee", country_es: "India", country_en: "India" },
    CurrencyPresetInfo { code: "BOB", name_es: "Boliviano", name_en: "Bolivian Boliviano", country_es: "Bolivia", country_en: "Bolivia" },
    CurrencyPresetInfo { code: "UYU", name_es: "Peso uruguayo", name_en: "Uruguayan Peso", country_es: "Uruguay", country_en: "Uruguay" },
    CurrencyPresetInfo { code: "PYG", name_es: "Guaraní paraguayo", name_en: "Paraguayan Guarani", country_es: "Paraguay", country_en: "Paraguay" },
    CurrencyPresetInfo { code: "DOP", name_es: "Peso dominicano", name_en: "Dominican Peso", country_es: "República Dominicana", country_en: "Dominican Republic" },
    CurrencyPresetInfo { code: "CRC", name_es: "Colón costarricense", name_en: "Costa Rican Colón", country_es: "Costa Rica", country_en: "Costa Rica" },
    CurrencyPresetInfo { code: "GTQ", name_es: "Quetzal guatemalteco", name_en: "Guatemalan Quetzal", country_es: "Guatemala", country_en: "Guatemala" },
    CurrencyPresetInfo { code: "HNL", name_es: "Lempira hondureño", name_en: "Honduran Lempira", country_es: "Honduras", country_en: "Honduras" },
    CurrencyPresetInfo { code: "NIO", name_es: "Córdoba nicaragüense", name_en: "Nicaraguan Córdoba", country_es: "Nicaragua", country_en: "Nicaragua" },
    CurrencyPresetInfo { code: "PAB", name_es: "Balboa panameño", name_en: "Panamanian Balboa", country_es: "Panamá", country_en: "Panama" },
    CurrencyPresetInfo { code: "VES", name_es: "Bolívar venezolano", name_en: "Venezuelan Bolívar", country_es: "Venezuela", country_en: "Venezuela" },
    CurrencyPresetInfo { code: "SEK", name_es: "Corona sueca", name_en: "Swedish Krona", country_es: "Suecia", country_en: "Sweden" },
    CurrencyPresetInfo { code: "NOK", name_es: "Corona noruega", name_en: "Norwegian Krone", country_es: "Noruega", country_en: "Norway" },
    CurrencyPresetInfo { code: "DKK", name_es: "Corona danesa", name_en: "Danish Krone", country_es: "Dinamarca", country_en: "Denmark" },
    CurrencyPresetInfo { code: "PLN", name_es: "Złoty polaco", name_en: "Polish Złoty", country_es: "Polonia", country_en: "Poland" },
    CurrencyPresetInfo { code: "CZK", name_es: "Corona checa", name_en: "Czech Koruna", country_es: "República Checa", country_en: "Czechia" },
    CurrencyPresetInfo { code: "HUF", name_es: "Forinto húngaro", name_en: "Hungarian Forint", country_es: "Hungría", country_en: "Hungary" },
    CurrencyPresetInfo { code: "RON", name_es: "Leu rumano", name_en: "Romanian Leu", country_es: "Rumanía", country_en: "Romania" },
    CurrencyPresetInfo { code: "TRY", name_es: "Lira turca", name_en: "Turkish Lira", country_es: "Turquía", country_en: "Turkey" },
    CurrencyPresetInfo { code: "RUB", name_es: "Rublo ruso", name_en: "Russian Ruble", country_es: "Rusia", country_en: "Russia" },
    CurrencyPresetInfo { code: "ZAR", name_es: "Rand sudafricano", name_en: "South African Rand", country_es: "Sudáfrica", country_en: "South Africa" },
    CurrencyPresetInfo { code: "AED", name_es: "Dírham emiratí", name_en: "UAE Dirham", country_es: "Emiratos Árabes Unidos", country_en: "United Arab Emirates" },
    CurrencyPresetInfo { code: "SAR", name_es: "Riyal saudí", name_en: "Saudi Riyal", country_es: "Arabia Saudita", country_en: "Saudi Arabia" },
    CurrencyPresetInfo { code: "ILS", name_es: "Nuevo séquel", name_en: "Israeli New Shekel", country_es: "Israel", country_en: "Israel" },
    CurrencyPresetInfo { code: "SGD", name_es: "Dólar de Singapur", name_en: "Singapore Dollar", country_es: "Singapur", country_en: "Singapore" },
    CurrencyPresetInfo { code: "HKD", name_es: "Dólar de Hong Kong", name_en: "Hong Kong Dollar", country_es: "Hong Kong", country_en: "Hong Kong" },
    CurrencyPresetInfo { code: "TWD", name_es: "Nuevo dólar taiwanés", name_en: "New Taiwan Dollar", country_es: "Taiwán", country_en: "Taiwan" },
    CurrencyPresetInfo { code: "THB", name_es: "Baht tailandés", name_en: "Thai Baht", country_es: "Tailandia", country_en: "Thailand" },
    CurrencyPresetInfo { code: "PHP", name_es: "Peso filipino", name_en: "Philippine Peso", country_es: "Filipinas", country_en: "Philippines" },
    CurrencyPresetInfo { code: "IDR", name_es: "Rupia indonesia", name_en: "Indonesian Rupiah", country_es: "Indonesia", country_en: "Indonesia" },
    CurrencyPresetInfo { code: "MYR", name_es: "Ringgit malayo", name_en: "Malaysian Ringgit", country_es: "Malasia", country_en: "Malaysia" },
    CurrencyPresetInfo { code: "NZD", name_es: "Dólar neozelandés", name_en: "New Zealand Dollar", country_es: "Nueva Zelanda", country_en: "New Zealand" },
];

pub fn preset_fallback_glyph(preset_id: &str) -> char {
    match preset_id {
        "custom" => glyph::TUNE,
        "lydia" => glyph::ACCOUNT_BALANCE_WALLET,
        "tipeee" => glyph::VOLUNTEER_ACTIVISM,
        "unitlink" => glyph::ALL_INCLUSIVE,
        "icq" => glyph::LOCAL_FLORIST,
        _ => glyph::PUBLIC,
    }
}

#[derive(Debug, Clone)]
pub struct WifiProfileInfo {
    pub ssid: String,
    pub password: String,
    pub auth: String,
    pub enc: String,
}

#[derive(Debug, Clone)]
pub struct BluetoothDeviceInfo {
    pub name: String,
    pub mac: String,
    pub connected: bool,
}

pub fn enumerate_windows_wifi_profiles() -> Vec<WifiProfileInfo> {
    #[cfg(target_os = "windows")]
    {
        let Ok(out) = crate::platform::hidden_command("netsh")
            .args(["wlan", "show", "profiles"])
            .output()
        else {
            return Vec::new();
        };
        let text = String::from_utf8_lossy(&out.stdout);
        let mut names = Vec::new();
        for line in text.lines() {
            if let Some((_, rhs)) = line.split_once(':') {
                let lhs = line[..line.len() - rhs.len() - 1].to_ascii_lowercase();
                if lhs.contains("perfil") || lhs.contains("profile") {
                    let s = rhs.trim();
                    if !s.is_empty() && !names.iter().any(|x| x == s) {
                        names.push(s.to_string());
                    }
                }
            }
        }
        let mut profiles = Vec::new();
        for name in names.into_iter().take(24) {
            let mut pwd = String::new();
            let mut auth = "WPA2-Personal".to_string();
            let mut enc = "AES".to_string();
            if let Ok(detail) = crate::platform::hidden_command("netsh")
                .args(["wlan", "show", "profile", &format!("name={name}"), "key=clear"])
                .output()
            {
                let dtext = String::from_utf8_lossy(&detail.stdout);
                for line in dtext.lines() {
                    if let Some((k, v)) = line.split_once(':') {
                        let kl = k.to_ascii_lowercase();
                        let val = v.trim();
                        if kl.contains("autentic") || kl.contains("authentic") {
                            if val.contains("Abierta") || val.contains("Open") {
                                auth = "Open".to_string();
                            } else if val.contains("WPA2") {
                                auth = "WPA2-Personal".to_string();
                            } else if val.contains("WPA") {
                                auth = "WPA/WPA2-Personal".to_string();
                            }
                        } else if kl.contains("cifrado") || kl.contains("cipher") {
                            if val.eq_ignore_ascii_case("CCMP") || val.contains("AES") {
                                enc = "AES".to_string();
                            } else if val.contains("TKIP") {
                                enc = "TKIP".to_string();
                            } else if val.contains("WEP") {
                                enc = "WEP".to_string();
                            } else if val.contains("Ningun") || val.contains("None") {
                                enc = "None".to_string();
                            }
                        } else if (kl.contains("clave") || kl.contains("key content"))
                            && !val.is_empty()
                            && val != "Absent"
                            && val != "Ausente"
                        {
                            pwd = val.to_string();
                        }
                    }
                }
            }
            profiles.push(WifiProfileInfo {
                ssid: name,
                password: pwd,
                auth,
                enc,
            });
        }
        profiles
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

pub fn enumerate_windows_bluetooth_devices() -> Vec<BluetoothDeviceInfo> {
    #[cfg(target_os = "windows")]
    {
        win_bt::list_paired_bluetooth_devices()
    }
    #[cfg(not(target_os = "windows"))]
    {
        Vec::new()
    }
}

pub fn pick_open_file(title: &str, filter_pairs: &[(&str, &str)]) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        win_dlg::open_or_save_file(false, title, filter_pairs)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, filter_pairs);
        None
    }
}

pub fn pick_save_file(title: &str, filter_pairs: &[(&str, &str)], default_name: &str) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let _ = default_name;
        win_dlg::open_or_save_file(true, title, filter_pairs)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (title, filter_pairs, default_name);
        None
    }
}

#[cfg(target_os = "windows")]
mod win_bt {
    use super::BluetoothDeviceInfo;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct SystemTime {
        year: u16,
        month: u16,
        dow: u16,
        day: u16,
        hour: u16,
        min: u16,
        sec: u16,
        ms: u16,
    }

    #[repr(C)]
    struct BluetoothDeviceSearchParams {
        dw_size: u32,
        f_return_authenticated: i32,
        f_return_remembered: i32,
        f_return_unknown: i32,
        f_return_connected: i32,
        f_issue_inquiry: i32,
        c_timeout_multiplier: u8,
        _pad: [u8; 3],
        h_radio: isize,
    }

    #[repr(C)]
    struct BluetoothDeviceInfoRaw {
        dw_size: u32,
        address: u64,
        ul_class_of_device: u32,
        f_connected: i32,
        f_remembered: i32,
        f_authenticated: i32,
        st_last_seen: SystemTime,
        st_last_used: SystemTime,
        sz_name: [u16; 248],
    }

    extern "system" {
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> isize;
        fn GetProcAddress(h_module: isize, lp_proc_name: *const u8) -> *const c_void;
    }

    type FnFirst = unsafe extern "system" fn(
        *const BluetoothDeviceSearchParams,
        *mut BluetoothDeviceInfoRaw,
    ) -> isize;
    type FnNext = unsafe extern "system" fn(isize, *mut BluetoothDeviceInfoRaw) -> i32;
    type FnClose = unsafe extern "system" fn(isize) -> i32;

    pub fn list_paired_bluetooth_devices() -> Vec<BluetoothDeviceInfo> {
        unsafe {
            let mut dll: Vec<u16> = "BluetoothApis.dll".encode_utf16().collect();
            dll.push(0);
            let h = LoadLibraryW(dll.as_ptr());
            if h == 0 {
                return Vec::new();
            }
            let p_first = GetProcAddress(h, c"BluetoothFindFirstDevice".as_ptr().cast::<u8>());
            let p_next = GetProcAddress(h, c"BluetoothFindNextDevice".as_ptr().cast::<u8>());
            let p_close = GetProcAddress(h, c"BluetoothFindDeviceClose".as_ptr().cast::<u8>());
            if p_first.is_null() || p_next.is_null() || p_close.is_null() {
                return Vec::new();
            }
            let first: FnFirst = std::mem::transmute(p_first);
            let next: FnNext = std::mem::transmute(p_next);
            let close: FnClose = std::mem::transmute(p_close);

            let params = BluetoothDeviceSearchParams {
                dw_size: std::mem::size_of::<BluetoothDeviceSearchParams>() as u32,
                f_return_authenticated: 1,
                f_return_remembered: 1,
                f_return_unknown: 0,
                f_return_connected: 1,
                f_issue_inquiry: 0,
                c_timeout_multiplier: 1,
                _pad: [0; 3],
                h_radio: 0,
            };
            let mut info: BluetoothDeviceInfoRaw = std::mem::zeroed();
            info.dw_size = std::mem::size_of::<BluetoothDeviceInfoRaw>() as u32;
            let find_h = first(&params, &mut info);
            if find_h == 0 || find_h == -1 {
                let _ = (null::<u8>(), null_mut::<u8>());
                return Vec::new();
            }
            let mut out = Vec::new();
            loop {
                let name_end = info.sz_name.iter().position(|&c| c == 0).unwrap_or(248);
                let name = String::from_utf16_lossy(&info.sz_name[..name_end])
                    .trim()
                    .to_string();
                let b = info.address.to_le_bytes();
                let mac = format!(
                    "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                    b[5], b[4], b[3], b[2], b[1], b[0]
                );
                if mac != "00:00:00:00:00:00" {
                    out.push(BluetoothDeviceInfo {
                        name: if name.is_empty() { mac.clone() } else { name },
                        mac,
                        connected: info.f_connected != 0,
                    });
                }
                std::ptr::write_bytes(&mut info, 0, 1);
                info.dw_size = std::mem::size_of::<BluetoothDeviceInfoRaw>() as u32;
                if next(find_h, &mut info) == 0 {
                    break;
                }
            }
            close(find_h);
            out
        }
    }
}

#[cfg(target_os = "windows")]
mod win_dlg {
    use std::ffi::c_void;
    use std::path::PathBuf;
    use std::ptr::{null, null_mut};

    #[repr(C)]
    struct OpenFileNameW {
        l_struct_size: u32,
        hwnd_owner: isize,
        h_instance: isize,
        lpstr_filter: *const u16,
        lpstr_custom_filter: *mut u16,
        n_max_cust_filter: u32,
        n_filter_index: u32,
        lpstr_file: *mut u16,
        n_max_file: u32,
        lpstr_file_title: *mut u16,
        n_max_file_title: u32,
        lpstr_initial_dir: *const u16,
        lpstr_title: *const u16,
        flags: u32,
        n_file_offset: u16,
        n_file_extension: u16,
        lpstr_def_ext: *const u16,
        l_cust_data: isize,
        lpfn_hook: isize,
        lp_template_name: *const u16,
        pv_reserved: *mut c_void,
        dw_reserved: u32,
        flags_ex: u32,
    }

    extern "system" {
        fn LoadLibraryW(lp_lib_file_name: *const u16) -> isize;
        fn GetProcAddress(h_module: isize, lp_proc_name: *const u8) -> *const c_void;
    }

    type FnDlg = unsafe extern "system" fn(*mut OpenFileNameW) -> i32;

    pub fn open_or_save_file(
        save: bool,
        title: &str,
        filter_pairs: &[(&str, &str)],
    ) -> Option<PathBuf> {
        unsafe {
            let mut dll: Vec<u16> = "comdlg32.dll".encode_utf16().collect();
            dll.push(0);
            let h = LoadLibraryW(dll.as_ptr());
            if h == 0 {
                return None;
            }
            let sym = if save {
                c"GetSaveFileNameW".as_ptr().cast::<u8>()
            } else {
                c"GetOpenFileNameW".as_ptr().cast::<u8>()
            };
            let ptr = GetProcAddress(h, sym);
            if ptr.is_null() {
                return None;
            }
            let dlg_fn: FnDlg = std::mem::transmute(ptr);

            let mut filter_w: Vec<u16> = Vec::new();
            for (desc, pat) in filter_pairs {
                filter_w.extend(desc.encode_utf16());
                filter_w.push(0);
                filter_w.extend(pat.encode_utf16());
                filter_w.push(0);
            }
            filter_w.push(0);

            let mut title_w: Vec<u16> = title.encode_utf16().collect();
            title_w.push(0);
            let mut file_buf = vec![0u16; 1024];

            let flags = if save {
                0x0000_0002 | 0x0000_0800 | 0x0000_0008 // OVERWRITEPROMPT | PATHMUSTEXIST | NOCHANGEDIR
            } else {
                0x0000_1000 | 0x0000_0800 | 0x0000_0008 // FILEMUSTEXIST | PATHMUSTEXIST | NOCHANGEDIR
            };

            let mut ofn = OpenFileNameW {
                l_struct_size: std::mem::size_of::<OpenFileNameW>() as u32,
                hwnd_owner: 0,
                h_instance: 0,
                lpstr_filter: filter_w.as_ptr(),
                lpstr_custom_filter: null_mut(),
                n_max_cust_filter: 0,
                n_filter_index: 1,
                lpstr_file: file_buf.as_mut_ptr(),
                n_max_file: file_buf.len() as u32,
                lpstr_file_title: null_mut(),
                n_max_file_title: 0,
                lpstr_initial_dir: null(),
                lpstr_title: title_w.as_ptr(),
                flags,
                n_file_offset: 0,
                n_file_extension: 0,
                lpstr_def_ext: null(),
                l_cust_data: 0,
                lpfn_hook: 0,
                lp_template_name: null(),
                pv_reserved: null_mut(),
                dw_reserved: 0,
                flags_ex: 0,
            };

            if dlg_fn(&mut ofn) != 0 {
                let end = file_buf.iter().position(|&c| c == 0).unwrap_or(file_buf.len());
                let s = String::from_utf16_lossy(&file_buf[..end]).trim().to_string();
                if s.is_empty() { None } else { Some(PathBuf::from(s)) }
            } else {
                None
            }
        }
    }
}
