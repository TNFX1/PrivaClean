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
    const app = /^app(\d+)$/.exec(key);
    if (app) return { title: VENDOR[i].replace("{n}", app[1]), known: true };
    return { title: humanize(key), known: false };
  }

  window.Labels = { label, humanize };
})();
