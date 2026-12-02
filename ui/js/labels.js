// Plain-language names for the hidden data the core reports, keyed by the core's stable field ids.
// Each entry: [English, Turkish]. Unknown keys (raw EXIF tag names) are humanized.
"use strict";
(function () {
  const L = {
    // location
    gps: ["Exact location", "Tam konum"],
    place: ["Nearby town", "Yakındaki yer"],
    gps_altitude: ["Altitude", "Yükseklik"],
    // device
    camera_make: ["Camera or phone maker", "Kamera veya telefon markası"],
    camera_model: ["Camera or phone model", "Kamera veya telefon modeli"],
    lens_make: ["Lens maker", "Lens markası"],
    lens_model: ["Lens model", "Lens modeli"],
    serial_number: ["Device serial number", "Cihaz seri numarası"],
    lens_serial_number: ["Lens serial number", "Lens seri numarası"],
    // time
    taken: ["When the photo was taken", "Fotoğrafın çekildiği an"],
    digitized: ["When it was saved", "Kaydedildiği an"],
    modified: ["Last changed", "Son değişiklik"],
    created: ["Created", "Oluşturulma"],
    last_printed: ["Last printed", "Son yazdırma"],
    timezone: ["Time zone", "Saat dilimi"],
    // people
    author: ["Author", "Yazar"],
    last_modified_by: ["Last edited by", "Son düzenleyen"],
    owner: ["Camera owner", "Kamera sahibi"],
    artist: ["Photographer", "Fotoğrafçı"],
    copyright: ["Copyright holder", "Telif sahibi"],
    company: ["Company", "Şirket"],
    manager: ["Manager", "Yönetici"],
    file_path: ["Folder it was saved in", "Kaydedildiği klasör"],
    xmp: ["Creator details (XMP)", "Oluşturan bilgisi (XMP)"],
    // software
    software: ["Editing app", "Düzenleme uygulaması"],
    creator: ["App that made it", "Oluşturan uygulama"],
    producer: ["App that saved it", "Kaydeden uygulama"],
    app_data: ["App's private data", "Uygulamanın özel verisi"],
    // other
    thumbnail: ["Hidden preview image", "Gizli önizleme resmi"],
    extra_images: ["Extra hidden pictures", "Ek gizli resimler"],
    exif: ["Camera data (damaged)", "Kamera verisi (bozuk)"],
    iptc: ["Press caption data", "Basın künye verisi"],
    comment: ["Comment", "Yorum"],
    user_comment: ["Comment", "Yorum"],
    description: ["Description", "Açıklama"],
    unique_id: ["Unique photo ID", "Fotoğrafa özel kimlik"],
    c2pa: ["Content Credentials (edit history)", "İçerik Kimliği (düzenleme geçmişi)"],
    revision: ["Times saved", "Kaydedilme sayısı"],
    editing_minutes: ["Minutes spent editing", "Düzenlemeye harcanan dakika"],
    template: ["Template", "Şablon"],
    hyperlink_base: ["Link base address", "Bağlantı temel adresi"],
    custom_properties: ["Custom properties", "Özel alanlar"],
    title: ["Title", "Başlık"],
    subject: ["Subject", "Konu"],
    keywords: ["Keywords", "Anahtar kelimeler"],
    category: ["Category", "Kategori"],
    content_status: ["Status", "Durum"],
    identifier: ["Identifier", "Tanımlayıcı"],
  };

  // Camera settings the core passes through under their EXIF tag names (category "other").
  const CAMERA = {
    ExposureTime: ["Exposure time (s)", "Pozlama süresi (sn)"],
    FNumber: ["Aperture (f-number)", "Diyafram (f değeri)"],
    ExposureProgram: ["Exposure program", "Pozlama programı"],
    PhotographicSensitivity: ["ISO", "ISO"],
    SensitivityType: ["Sensitivity type", "Hassasiyet türü"],
    ShutterSpeedValue: ["Shutter speed (APEX)", "Enstantane hızı (APEX)"],
    ApertureValue: ["Aperture (APEX)", "Diyafram (APEX)"],
    BrightnessValue: ["Brightness (APEX)", "Parlaklık (APEX)"],
    ExposureBiasValue: ["Exposure compensation", "Pozlama telafisi"],
    MaxApertureValue: ["Widest aperture", "En geniş diyafram"],
    MeteringMode: ["Metering mode", "Ölçüm modu"],
    LightSource: ["Light source", "Işık kaynağı"],
    Flash: ["Flash", "Flaş"],
    FocalLength: ["Focal length (mm)", "Odak uzaklığı (mm)"],
    FocalLengthIn35mmFilm: ["Focal length, 35 mm equivalent", "Odak uzaklığı, 35 mm karşılığı"],
    SubjectArea: ["Subject area", "Konunun yeri"],
    SubjectDistance: ["Subject distance", "Konu uzaklığı"],
    SubjectDistanceRange: ["Subject distance range", "Konu uzaklığı aralığı"],
    MakerNote: ["Maker's private data", "Üreticinin özel verisi"],
    SubSecTime: ["Fraction of a second", "Saniye kesri"],
    SubSecTimeOriginal: ["Fraction of a second (taken)", "Saniye kesri (çekim)"],
    SubSecTimeDigitized: ["Fraction of a second (saved)", "Saniye kesri (kayıt)"],
    SensingMethod: ["Sensor type", "Sensör türü"],
    FileSource: ["File source", "Dosya kaynağı"],
    SceneType: ["Scene type", "Sahne türü"],
    CustomRendered: ["Image processing", "Görüntü işleme"],
    ExposureMode: ["Exposure mode", "Pozlama modu"],
    WhiteBalance: ["White balance", "Beyaz dengesi"],
    DigitalZoomRatio: ["Digital zoom", "Dijital yakınlaştırma"],
    SceneCaptureType: ["Scene mode", "Çekim modu"],
    GainControl: ["Gain control", "Kazanç kontrolü"],
    Contrast: ["Contrast", "Kontrast"],
    Saturation: ["Saturation", "Doygunluk"],
    Sharpness: ["Sharpness", "Keskinlik"],
    CompositeImage: ["Composite image", "Birleşik görüntü"],
    LensSpecification: ["Lens specification", "Lens özellikleri"],
  };

  // Turkish for the EXIF library's English value words, used only on CAMERA keys (never on free text).
  const VALUE_TR = {
    "not fired": "patlamadı", "fired": "patladı",
    "no return light detection function": "dönüş ışığı algılanmıyor",
    "return light status 1 (reserved)": "dönüş ışığı durumu 1 (ayrılmış)",
    "return light not detected": "dönüş ışığı algılanmadı", "return light detected": "dönüş ışığı algılandı",
    "auto mode 0 (unknown)": "mod bilinmiyor", "forced": "zorla", "suppressed": "kapalı", "auto": "otomatik",
    "no function present": "flaş yok", "red-eye reduction": "kırmızı göz azaltma", "unknown MSB bits": "bilinmeyen bitler",
    "not defined": "tanımsız", "manual": "elle", "normal program": "normal program",
    "aperture priority": "diyafram öncelikli", "shutter priority": "enstantane öncelikli",
    "creative program": "yaratıcı program", "action program": "hareket programı",
    "portrait mode": "portre modu", "landscape mode": "manzara modu",
    "unknown": "bilinmiyor", "average": "ortalama", "center-weighted average": "merkez ağırlıklı ortalama",
    "spot": "nokta", "multi-spot": "çok noktalı", "pattern": "matris", "partial": "kısmi", "other": "diğer",
    "daylight": "gün ışığı", "fluorescent": "floresan", "tungsten": "akkor (tungsten)", "flash": "flaş",
    "fine weather": "açık hava", "cloudy weather": "bulutlu hava", "shade": "gölge",
    "standard light A": "standart ışık A", "standard light B": "standart ışık B", "standard light C": "standart ışık C",
    "ISO studio tungsten": "ISO stüdyo akkor ışığı",
    "one-chip color area sensor": "tek çipli renkli sensör", "two-chip color area sensor": "iki çipli renkli sensör",
    "three-chip color area sensor": "üç çipli renkli sensör", "color sequential area sensor": "sıralı renkli alan sensörü",
    "trilinear sensor": "üç çizgili sensör", "color sequential linear sensor": "sıralı renkli çizgi sensörü",
    "others": "diğer", "transparency scanner": "slayt tarayıcı", "reflective scanner": "belge tarayıcı",
    "digital still camera": "dijital fotoğraf makinesi", "directly photographed image": "doğrudan çekilmiş görüntü",
    "normal process": "normal", "custom process": "özel işleme",
    "auto exposure": "otomatik pozlama", "manual exposure": "elle pozlama", "auto bracket": "otomatik basamaklama",
    "auto white balance": "otomatik", "manual white balance": "elle", "unused": "kullanılmadı",
    "standard": "standart", "landscape": "manzara", "portrait": "portre", "night scene": "gece",
    "none": "yok", "low gain up": "düşük artış", "high gain up": "yüksek artış",
    "low gain down": "düşük azalış", "high gain down": "yüksek azalış",
    "normal": "normal", "soft": "yumuşak", "hard": "sert",
    "low saturation": "düşük", "high saturation": "yüksek",
    "macro": "makro", "close view": "yakın", "distant view": "uzak",
    "non-composite": "birleşik değil", "composite (general)": "birleşik", "composite (at the moment of shooting)": "çekim anında birleşik",
  };

  /** The value as the person should read it: camera words in Turkish, "present" as Yes/Var. */
  function value(key, v, lang) {
    if (v === "present") return lang === "tr" ? "Var" : "Yes";
    if (lang !== "tr" || !CAMERA[key]) return v;
    return v.split(", ").map((part) => VALUE_TR[part] || part).join(", ");
  }

  const VENDOR = ["Vendor data ({n})", "Üretici verisi ({n})"];
  const IN_IMAGE = ["In {file}: ", "{file} içinde: "];

  function humanize(key) {
    const words = key.replace(/_/g, " ").replace(/([a-z])([A-Z])/g, "$1 $2").toLowerCase().trim();
    return words.charAt(0).toUpperCase() + words.slice(1);
  }

  /** { title, known } for a core field key in "en" or "tr". */
  function label(key, lang) {
    const i = lang === "tr" ? 1 : 0;
    const sep = key.indexOf(": ");
    if (sep > 0) {
      const inner = label(key.slice(sep + 2), lang);
      const title = IN_IMAGE[i].replace("{file}", key.slice(0, sep)) + inner.title.charAt(0).toLowerCase() + inner.title.slice(1);
      return { title, known: inner.known };
    }
    if (L[key]) return { title: L[key][i], known: true };
    if (CAMERA[key]) return { title: CAMERA[key][i], known: true };
    const app = /^app(\d+)$/.exec(key);
    if (app) return { title: VENDOR[i].replace("{n}", app[1]), known: true };
    return { title: humanize(key), known: false };
  }

  window.Labels = { label, value, humanize };
})();
