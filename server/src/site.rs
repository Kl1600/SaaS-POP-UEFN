//! Référencement du site (#1234) : titre, description et aperçu (Open Graph, Twitter) propres à chaque page et à chaque
//! langue, injectés par le serveur dans index.html (les robots de Discord ou de Google ne lancent pas le JavaScript),
//! vrais /robots.txt et /sitemap.xml, et une vraie 404 pour une adresse inconnue.
//! La langue d'une page : `?lang=fr|en`, la langue de /docs/{fr,en}/…, sinon l'en-tête Accept-Language (français par
//! défaut, comme le site).

use axum::{
    body::Body,
    http::{header, HeaderMap, HeaderValue, Method, Request, StatusCode},
    response::{IntoResponse, Response},
};
use tower_http::services::ServeDir;

#[derive(Clone, Copy)]
pub enum Lang {
    Fr,
    En,
}

/// Une page par ligne : sitemap (o/n) | chemin | titre fr | description fr | titre en | description en ; puis
/// l'accueil de /docs, l'application et la 404. Connexion et Game Jam (qui peut être éteinte) : hors du sitemap.
const PAGES: &str = "\
o|/|POP Forge · L’espace de travail des créateurs UEFN|Planifie ta map, fais-la construire par ton IA dans UEFN et partage les gains. Du premier post-it à la sortie, tout est dans POP Forge.|POP Forge · The workspace for UEFN creators|Plan your map, let your AI build it in UEFN and share the earnings. From the first sticky note to release, it’s all in POP Forge.
o|/inscription|Créer un compte · POP|Créez votre compte POP gratuit pour une map, puis téléchargez POP Forge sur votre PC Windows.|Create an account · POP|Create your free POP account for one map, then download POP Forge on your Windows PC.
n|/connexion|Connexion · POP|Connectez-vous à votre compte POP : abonnement, paramètres et téléchargement de POP Forge.|Sign in · POP|Sign in to your POP account: subscription, settings and POP Forge download.
n|/jam|Game Jam · POP Forge|La Game Jam de POP Forge : créez une map Fortnite (UEFN) en équipe, avec POP Forge.|Game Jam · POP Forge|The POP Forge Game Jam: build a Fortnite (UEFN) map as a team, with POP Forge.
o|/mentions-legales|Mentions légales · POP|Mentions légales de POP : éditeur du site, directeur de la publication et hébergeur.|Legal notice · POP|POP legal notice: site publisher, publication director and host.
o|/confidentialite|Confidentialité · POP|Politique de confidentialité de POP : données collectées, finalités, durées de conservation et vos droits (RGPD).|Privacy · POP|POP privacy policy: data collected, purposes, retention periods and your rights (GDPR).
o|/cgu|Conditions d’utilisation · POP|Conditions générales d’utilisation de POP et de POP Forge.|Terms of use · POP|Terms of use of POP and POP Forge.
o|/cgv|Conditions de vente · POP|Conditions générales de vente des abonnements POP : prix, paiement, résiliation et rétractation.|Terms of sale · POP|Terms of sale of POP subscriptions: prices, payment, cancellation and withdrawal.
o|/cookies|Cookies · POP|Les cookies utilisés par POP : uniquement ceux nécessaires au fonctionnement du site.|Cookies · POP|The cookies used by POP: only those needed for the site to work.
n|docs|Documentation POP|Documentation de POP et de POP Forge : démarrer, connecter une IA, construire dans UEFN, dépannage.|POP Documentation|POP and POP Forge documentation: getting started, connecting an AI, building in UEFN, troubleshooting.
n|app|POP|POP Forge, l’espace de travail des créateurs UEFN.|POP|POP Forge, the workspace for UEFN creators.
n|404|Page introuvable · POP|Cette adresse ne mène à aucune page de POP.|Page not found · POP|This address does not lead to any POP page.";

/// Premiers segments des adresses de l'application (web/src/main.tsx, siteRoutes.tsx, liens des e-mails et des
/// notifications, POP Forge sous /forge/…, ancienne adresse /login) : statut 200, sans référencement.
const APP: &str = "login invitation lien reinitialiser verifier-email activer desabonnement autoriser vitrine forge \
                   parametres abonnement admin aide nouveautes map studio analyse pages tableau planifier taches \
                   organiseur ia lancer remunerer equipe";

/// Ce que le serveur met dans le `<head>` d'une page.
pub struct Meta {
    pub statut: StatusCode,
    pub titre: String,
    pub description: String,
    /// Page à référencer : adresses canoniques fr et en (chemin et requête).
    pub alternates: Option<(String, String)>,
}

fn l<'a>(lang: Lang, fr: &'a str, en: &'a str) -> &'a str {
    [fr, en][lang as usize]
}

fn pages() -> impl Iterator<Item = Vec<&'static str>> {
    PAGES.lines().map(|x| x.split('|').collect())
}

/// Langue demandée : `?lang=`, sinon la première langue d'Accept-Language (français si absent).
pub fn langue(query: Option<&str>, headers: &HeaderMap) -> Lang {
    for p in query.unwrap_or("").split('&') {
        match p {
            "lang=en" => return Lang::En,
            "lang=fr" => return Lang::Fr,
            _ => {}
        }
    }
    let a = headers
        .get(header::ACCEPT_LANGUAGE)
        .and_then(|v| v.to_str().ok());
    match a.map(|a| a.trim().to_ascii_lowercase()) {
        Some(a) if !a.is_empty() && a != "*" && !a.starts_with("fr") => Lang::En,
        _ => Lang::Fr,
    }
}

/// Sommaire de la documentation (web/public/doc/sommaire.json) : (slug, titre fr, titre en).
fn sommaire(web: &str) -> Vec<(String, String, String)> {
    let v: serde_json::Value = std::fs::read_to_string(format!("{web}/doc/sommaire.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    let sections = v.as_array().cloned().unwrap_or_default();
    sections
        .iter()
        .flat_map(|s| s["pages"].as_array().cloned().unwrap_or_default())
        .filter_map(|p| {
            let t = |k: &str| p["titre"][k].as_str().map(String::from);
            Some((p["slug"].as_str()?.to_string(), t("fr")?, t("en")?))
        })
        .collect()
}

/// Premier paragraphe d'une page Markdown, sans la mise en forme, coupé vers 160 caractères.
fn resume_md(md: &str) -> String {
    let debut = |p: &&str| !p.is_empty() && !p.starts_with(['#', '-', '|']);
    let para = md.split("\n\n").map(str::trim).find(debut).unwrap_or("");
    let mut t = String::new();
    let mut it = para.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '*' | '`' | '[' => {}
            // Lien [texte](adresse) : on ne garde que le texte.
            ']' if it.peek() == Some(&'(') => while it.next().is_some_and(|x| x != ')') {},
            _ => t.push(c),
        }
    }
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if t.chars().count() <= 160 {
        return t;
    }
    let mut c: String = t.chars().take(157).collect();
    c.truncate(c.rfind(' ').unwrap_or(c.len()));
    c + "…"
}

/// Ligne du tableau PAGES (pages publiques, et « 404 », « app », « docs »).
fn ligne(cle: &str) -> Option<Vec<&'static str>> {
    pages().find(|p| p[1] == cle)
}

fn page(p: &[&str], lang: Lang, alternates: Option<(String, String)>) -> Meta {
    let (i, statut) = (
        2 + 2 * lang as usize,
        [StatusCode::OK, StatusCode::NOT_FOUND],
    );
    let (titre, description) = (p[i].to_string(), p[i + 1].to_string());
    let statut = statut[(p[1] == "404") as usize];
    Meta {
        statut,
        titre,
        description,
        alternates,
    }
}

/// Titre, description et statut de la page à `path`.
pub fn meta(web: &str, path: &str, lang: Lang) -> Meta {
    let path = Some(path.trim_end_matches('/'))
        .filter(|p| !p.is_empty())
        .unwrap_or("/");
    let introuvable = || page(&ligne("404").unwrap(), lang, None);
    if let Some(p) = ligne(path).filter(|_| path.starts_with('/')) {
        let alt = (p[0] == "o").then(|| (path.to_string(), format!("{path}?lang=en")));
        return page(&p, lang, alt);
    }
    let segs: Vec<&str> = path.trim_start_matches('/').split('/').collect();
    if segs[0] == "docs" && segs.len() <= 3 {
        let (dl, slug) = match (segs.get(1), segs.get(2)) {
            (Some(&"en"), s) => (Lang::En, s.copied()),
            (Some(&"fr"), s) => (Lang::Fr, s.copied()),
            (None, _) => (lang, None),
            _ => (lang, Some("")),
        };
        let Some(slug) = slug else {
            return page(&ligne("docs").unwrap(), dl, None);
        };
        let Some((slug, fr, en)) = sommaire(web).into_iter().find(|p| p.0 == slug) else {
            return introuvable();
        };
        let md = std::fs::read_to_string(format!("{web}/doc/{}/{slug}.md", l(dl, "fr", "en")));
        let alt = (format!("/docs/fr/{slug}"), format!("/docs/en/{slug}"));
        let doc = l(dl, "Documentation POP", "POP Documentation");
        let titre = format!("{} · {doc}", l(dl, &fr, &en));
        let d = resume_md(&md.unwrap_or_default());
        return page(&["o", "", &titre, &d, &titre, &d], dl, Some(alt));
    }
    if APP.split_whitespace().any(|a| a == segs[0]) {
        return page(&ligne("app").unwrap(), lang, None);
    }
    introuvable()
}

fn esc(s: &str) -> String {
    let s = s.replace('&', "&amp;").replace('<', "&lt;");
    s.replace('>', "&gt;").replace('"', "&quot;")
}

/// Remplace le titre et la description d'index.html et ajoute les balises de la page.
pub fn injecter(html: &str, m: &Meta, lang: Lang, base: &str, path: &str) -> String {
    let mut h = html.to_string();
    if let (Some(a), Some(b)) = (h.find("<title>"), h.find("</title>")) {
        h.replace_range(a..b + "</title>".len(), "");
    }
    if let Some(a) = h.find("<meta name=\"description\"") {
        if let Some(b) = h[a..].find('>') {
            h.replace_range(a..a + b + 1, "");
        }
    }
    let lc = l(lang, "fr", "en");
    h = h.replacen("<html lang=\"fr\">", &format!("<html lang=\"{lc}\">"), 1);
    let (t, d, loc) = (
        esc(&m.titre),
        esc(&m.description),
        l(lang, "fr_FR", "en_GB"),
    );
    let url = match &m.alternates {
        Some((fr, en)) => format!("{base}{}", l(lang, fr, en)),
        None => format!("{base}{}", esc(path)),
    };
    let mut b = format!(
        r#"<title>{t}</title>
    <meta name="description" content="{d}" />
    <meta property="og:type" content="website" />
    <meta property="og:site_name" content="POP" />
    <meta property="og:locale" content="{loc}" />
    <meta property="og:title" content="{t}" />
    <meta property="og:description" content="{d}" />
    <meta property="og:url" content="{url}" />
    <meta property="og:image" content="{base}/og.png" />
    <meta property="og:image:width" content="1200" />
    <meta property="og:image:height" content="630" />
    <meta property="og:image:alt" content="POP Forge" />
    <meta name="twitter:card" content="summary_large_image" />
    <meta name="twitter:title" content="{t}" />
    <meta name="twitter:description" content="{d}" />
    <meta name="twitter:image" content="{base}/og.png" />
"#
    );
    match &m.alternates {
        Some((fr, en)) => {
            b += &format!("    <link rel=\"canonical\" href=\"{url}\" />\n");
            for (hl, u) in [("fr", fr), ("en", en), ("x-default", fr)] {
                b += &format!(
                    "    <link rel=\"alternate\" hreflang=\"{hl}\" href=\"{base}{u}\" />\n"
                );
            }
        }
        None => b += "    <meta name=\"robots\" content=\"noindex\" />\n",
    }
    // Lu par l'interface (web/src/pages/NotFound.tsx) pour afficher la page 404.
    if m.statut == StatusCode::NOT_FOUND {
        b += "    <meta name=\"pop-statut\" content=\"404\" />\n";
    }
    let i = h.find("</head>").unwrap_or(h.len());
    h.insert_str(i, &(b + "  "));
    h
}

/// Fichier de l'interface s'il existe, sinon la page (index.html avec ses balises), en 200 ou en 404.
pub async fn servir(web: String, req: Request<Body>) -> Response {
    let (uri, headers, method) = (
        req.uri().clone(),
        req.headers().clone(),
        req.method().clone(),
    );
    let mut fichiers = ServeDir::new(&web).append_index_html_on_directories(false);
    if let Ok(r) = fichiers.try_call(req).await {
        if r.status() != StatusCode::NOT_FOUND {
            return r.into_response();
        }
    }
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::NOT_FOUND.into_response();
    }
    let Ok(html) = tokio::fs::read_to_string(format!("{web}/index.html")).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let lang = langue(uri.query(), &headers);
    let m = meta(&web, uri.path(), lang);
    let base = crate::billing::origine(&headers);
    let corps = injecter(&html, &m, lang, &base, uri.path());
    let html = HeaderValue::from_static("text/html; charset=utf-8");
    let mut r = (m.statut, [(header::CONTENT_TYPE, html)], corps).into_response();
    let vary = HeaderValue::from_static("Accept-Language");
    r.headers_mut().insert(header::VARY, vary);
    r
}

/// `GET /robots.txt`.
pub async fn robots(headers: HeaderMap) -> Response {
    let base = crate::billing::origine(&headers);
    let interdit = "/api/ /map/ /studio/ /forge/ /parametres /abonnement /admin".split(' ');
    let lignes: String = interdit.map(|p| format!("Disallow: {p}\n")).collect();
    let t = format!("User-agent: *\nAllow: /\n{lignes}\nSitemap: {base}/sitemap.xml\n");
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], t).into_response()
}

/// `GET /sitemap.xml` : pages publiques, en français et en anglais (pas l'application).
pub async fn sitemap(headers: HeaderMap) -> Response {
    let base = crate::billing::origine(&headers);
    let web = std::env::var("POP_WEB_DIR").unwrap_or_else(|_| "../web/dist".into());
    let xml = [(header::CONTENT_TYPE, "application/xml; charset=utf-8")];
    (xml, plan(&web, &base)).into_response()
}

fn plan(web: &str, base: &str) -> String {
    let publiques = pages().filter(|p| p[0] == "o").map(|p| p[1].to_string());
    let mut paires: Vec<_> = publiques.map(|p| (p.clone(), p + "?lang=en")).collect();
    for (slug, _, _) in sommaire(web) {
        paires.push((format!("/docs/fr/{slug}"), format!("/docs/en/{slug}")));
    }
    let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<urlset xmlns=\"http://www.sitemaps.org/schemas/sitemap/0.9\" xmlns:xhtml=\"http://www.w3.org/1999/xhtml\">\n");
    let u = |p: &str| esc(&format!("{base}{p}"));
    for (fr, en) in &paires {
        let (f, e) = (u(fr), u(en));
        for loc in [&f, &e] {
            x += &format!("  <url><loc>{loc}</loc><xhtml:link rel=\"alternate\" hreflang=\"fr\" href=\"{f}\"/><xhtml:link rel=\"alternate\" hreflang=\"en\" href=\"{e}\"/></url>\n");
        }
    }
    x + "</urlset>\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dossier web de test (index.html comme celui de Vite, une image, la doc), effacé à la fin.
    const FICHIERS: &str = r#"index.html=<html lang="fr"><head><meta name="description" content="POP" /><title>POP</title></head><body><div id="root"></div></body></html>
og.png=png
doc/sommaire.json=[{"pages":[{"slug":"bienvenue","titre":{"fr":"Bienvenue","en":"Welcome"}}]}]
doc/fr/bienvenue.md=# Bienvenue\n\n**POP Forge** est l'espace, voir [la doc](/docs).\n\n## A\n
doc/en/bienvenue.md=# Welcome\n\nPOP Forge is the workspace.\n"#;
    struct Web(String);
    impl Drop for Web {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn web_de_test(nom: &str) -> Web {
        let w = std::env::temp_dir().join(format!("pop-site-{}-{nom}", std::process::id()));
        let w = w.to_string_lossy().to_string();
        for l in FICHIERS.lines() {
            let (f, c) = l.split_once('=').unwrap();
            let p = std::path::Path::new(&w).join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, c.replace("\\n", "\n")).unwrap();
        }
        Web(w)
    }

    async fn get(w: &Web, uri: &str, entetes: &[(&str, &str)]) -> (StatusCode, HeaderMap, String) {
        let b = Request::builder().uri(uri);
        let b = entetes.iter().fold(b, |b, (k, v)| b.header(*k, *v));
        let r = servir(w.0.clone(), b.body(Body::empty()).unwrap()).await;
        let (s, h) = (r.status(), r.headers().clone());
        let corps = axum::body::to_bytes(r.into_body(), 1 << 20).await.unwrap();
        (s, h, String::from_utf8_lossy(&corps).to_string())
    }

    fn balise(html: &str, debut: &str) -> String {
        let i = html.find(debut).unwrap_or_else(|| panic!("{debut} absent")) + debut.len();
        html[i..].split(['"', '<']).next().unwrap().to_string()
    }

    #[tokio::test]
    async fn titres_descriptions_et_apercu_par_page_et_par_langue() {
        let w = web_de_test("titres");
        let publiques = pages().filter(|p| p[1].starts_with('/'));
        let par_langue = |p: Vec<&str>| ["fr", "en"].map(|l| format!("{}?lang={l}", p[1]));
        let mut uris: Vec<String> = publiques.flat_map(par_langue).collect();
        uris.extend(["/docs/fr/bienvenue".into(), "/docs/en/bienvenue".into()]);
        let mut vus = std::collections::HashSet::new();
        for uri in &uris {
            let (s, h, html) = get(&w, uri, &[("user-agent", "Discordbot/2.0")]).await;
            let ct = h[header::CONTENT_TYPE].to_str().unwrap();
            let titre = balise(&html, "<title>");
            let desc = balise(&html, "description\" content=\"");
            let ok = s == StatusCode::OK
                && ct == "text/html; charset=utf-8"
                && titre != "POP"
                && html.matches("<title>").count() == 1
                && html.matches("name=\"description\"").count() == 1
                && !html.contains("pop-statut")
                && html.contains("twitter:card")
                && balise(&html, "\"og:image\" content=\"").ends_with("/og.png")
                && balise(&html, "\"og:title\" content=\"") == titre;
            assert!(ok, "{uri} : {html}");
            vus.insert((titre, desc));
        }
        assert_eq!(vus.len(), uris.len(), "titre ou description en double");
        let (_, _, en) = get(&w, "/cgu", &[("accept-language", "en-US,en;q=0.9")]).await;
        let ok = en.contains("<title>Terms of use · POP</title>") && en.contains("lang=\"en\"");
        let (_, _, fr) = get(&w, "/cgu", &[]).await;
        let t = "<title>Conditions d’utilisation · POP</title>";
        assert!(ok && fr.contains(t) && fr.contains("canonical"));
        let (_, _, doc) = get(&w, "/docs/fr/bienvenue", &[]).await;
        assert!(doc.contains("<title>Bienvenue · Documentation POP</title>"));
        let d = balise(&doc, "name=\"description\" content=\"");
        assert_eq!(d, "POP Forge est l'espace, voir la doc.");
        assert_eq!(get(&w, "/og.png", &[]).await.0, StatusCode::OK);
        let long = resume_md(&format!("# T\n\n{}", "mot ".repeat(80)));
        assert!(long.ends_with('…') && long.chars().count() <= 160);
    }

    #[tokio::test]
    async fn adresse_inconnue_en_404_et_routes_de_l_appli_inchangees() {
        let w = web_de_test("404");
        for u in "/nimportequoi /a/b /docs/fr/inconnue /docs/fr/bienvenue/x/y /downloads/x.exe /404"
            .split(' ')
        {
            let (s, _, html) = get(&w, u, &[]).await;
            let t = "<title>Page introuvable · POP</title>";
            let marque = html.contains("<meta name=\"pop-statut\" content=\"404\" />");
            let ok = s == StatusCode::NOT_FOUND && marque && html.contains("noindex");
            assert!(
                ok && html.contains(t) && html.contains("id=\"root\""),
                "{u}"
            );
        }
        let app = "/ /connexion /login /inscription /invitation/abc /lien/abc /reinitialiser/abc /verifier-email/a \
                   /activer?code=1 /desabonnement?t=x /autoriser?client_id=x /vitrine /forge /forge/terminal \
                   /forge/map/3/taches /parametres?onglet=uefn /abonnement /admin /aide /nouveautes /map/12 \
                   /map/12/taches?q=%233 /map/12/ /studio/2/equipe /analyse/idees /taches /equipe?tab=maps /docs \
                   /docs/en /jam /cookies";
        for u in app.split_whitespace() {
            let (s, _, html) = get(&w, u, &[]).await;
            assert!(s == StatusCode::OK && !html.contains("pop-statut"), "{u}");
        }
        let post = Request::post("/nimportequoi").body(Body::empty()).unwrap();
        assert_ne!(servir(w.0.clone(), post).await.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn robots_et_sitemap() {
        let mut h = HeaderMap::new();
        h.insert("host", "pop.test".parse().unwrap());
        let r = robots(h.clone()).await;
        let ct = r.headers()[header::CONTENT_TYPE].clone();
        let t = axum::body::to_bytes(r.into_body(), 1 << 16).await.unwrap();
        let t = String::from_utf8_lossy(&t);
        let ok = t.starts_with("User-agent: *\n") && t.contains("Disallow: /api/");
        assert!(ok && t.contains("/sitemap.xml\n") && ct == "text/plain; charset=utf-8");
        let ct = sitemap(h).await.headers()[header::CONTENT_TYPE].clone();
        assert_eq!(ct, "application/xml; charset=utf-8");
        let w = web_de_test("sitemap");
        let x = plan(&w.0, "https://pop.test");
        assert!(x.starts_with("<?xml") && x.contains("<urlset") && x.ends_with("</urlset>\n"));
        for loc in "/ /?lang=en /cgu?lang=en /docs/fr/bienvenue /docs/en/bienvenue".split(' ') {
            assert!(
                x.contains(&format!("<loc>https://pop.test{loc}</loc>")),
                "{loc}"
            );
        }
        for app in "/map/ /forge /parametres /admin /connexion /404 app".split(' ') {
            let ok = !x.contains(&format!("pop.test{app}")) && !x.contains(&format!("test/{app}"));
            assert!(ok, "{app}");
        }
    }
}
