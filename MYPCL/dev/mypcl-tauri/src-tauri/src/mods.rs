use crate::config::ConfigStore;
use crate::http::{build_download_client, build_http_client};
use crate::models::{
    DownloadResourceRequest, InstallModrinthRequest, ListProjectVersionsRequest, LocalModInfo,
    ModInstallResult, ModrinthProjectHit, ModrinthProjectVersion, ModrinthSearchResult,
    OfflineSkinInfo, PortablePaths, ResourceDownloadResult, SearchModrinthRequest, SkinSetupResult,
};
use base64::engine::general_purpose::STANDARD as BASE64_STD;
use base64::Engine;
use chrono::{DateTime, Utc};
use futures_util::future::join_all;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

const MODRINTH_API: &str = "https://api.modrinth.com/v2";
const MODRINTH_MIRROR_API: &str = "https://mod.mcimirror.top/modrinth/v2";

/// Built-in instant Chinese -> English hot Minecraft mod/pack/shader dictionary.
/// Returns (canonical_zh_title, english_search_query) pairs.
const HOT_ZH_MODS: &[(&[&str], &str, &str)] = &[
    // 联机 / 局域网
    (&["自定义局域网", "局域网联机", "自定义联机", "lan"], "自定义局域网联机", "LAN Server Properties"),
    (&["e4mc", "公网联机", "内网穿透"], "e4mc 局域网穿透", "e4mc"),
    (&["世界托管", "房主"], "World Host 世界托管", "World Host"),
    (&["联机"], "Essential 联机", "Essential"),
    // 性能与画质优化
    (&["钠", "sodium"], "钠", "Sodium"),
    (&["钠扩展", "钠附加"], "钠扩展", "Sodium Extra"),
    (&["锂"], "锂", "Lithium"),
    (&["磷"], "磷", "Phosphor"),
    (&["星光"], "星光", "Starlight"),
    (&["铁氧体", "内存优化"], "铁氧体磁芯", "FerriteCore"),
    (&["实体剔除"], "实体剔除", "Entity Culling"),
    (&["更多剔除"], "更多剔除", "MoreCulling"),
    (&["内存泄漏"], "内存泄漏修复", "Memory Leak Fix"),
    (&["现代修复"], "现代修复", "ModernFix"),
    (&["立即重绘"], "立即重绘", "ImmediatelyFast"),
    (&["动态光源"], "动态光源", "LambDynamicLights"),
    (&["光影", "虹膜"], "Iris 光影", "Iris Shaders"),
    (&["互补光影", "互补"], "互补光影", "Complementary"),
    (&["物理"], "物理模组", "Physics Mod"),
    (&["缩放", "望远镜"], "Zoomify 缩放", "Zoomify"),
    (&["优化", "流畅", "帧率", "fps"], "极致优化", "Fabulously Optimized"),
    (&["高清修复"], "OptiFine 高清修复", "OptiFine"),
    (&["第一人称"], "第一人称模型", "First-person Model"),
    (&["平滑"], "平滑字体/动画", "Smooth Boot"),
    // 实用工具与界面
    (&["投影", "原理图", "蓝图"], "投影", "Litematica"),
    (&["小地图", "地图"], "Xaero的小地图", "Xaero's Minimap"),
    (&["世界地图", "大地图"], "Xaero的世界地图", "Xaero's World Map"),
    (&["旅行地图"], "旅行地图", "JourneyMap"),
    (&["连锁挖矿", "连锁采集", "连锁"], "FTB连锁挖矿", "FTB Ultimine"),
    (&["物品管理器", "合成表", "jei"], "JEI 物品管理器", "Just Enough Items"),
    (&["emi"], "EMI 物品管理器", "EMI"),
    (&["rei"], "REI 物品管理器", "Roughly Enough Items"),
    (&["玉", "高亮", "方块信息"], "Jade 玉", "Jade"),
    (&["苹果皮", "饱食度"], "苹果皮", "AppleSkin"),
    (&["鼠标手势", "背包整理", "整理"], "鼠标手势", "Mouse Tweaks"),
    (&["语音", "麦克风"], "简单语音聊天", "Simple Voice Chat"),
    (&["自定义皮肤", "万用皮肤", "皮肤加载"], "万用皮肤补丁", "CustomSkinLoader"),
    (&["模组菜单"], "模组菜单", "Mod Menu"),
    (&["布料配置"], "Cloth Config API", "Cloth Config"),
    (&["传送石碑", "传送碑"], "传送石碑", "Waystones"),
    (&["墓碑"], "墓碑", "Gravestone Mod"),
    (&["背包"], "精妙背包", "Sophisticated Backpacks"),
    (&["抽屉"], "储物抽屉", "Storage Drawers"),
    (&["应用能源"], "应用能源2", "Applied Energistics 2"),
    (&["精致存储"], "精致存储", "Refined Storage"),
    (&["信雅互联"], "信雅互联", "Sinytra Connector"),
    // 热门玩法与整合包
    (&["机械动力"], "机械动力", "Create"),
    (&["暮色森林", "暮色"], "暮色森林", "Twilight Forest"),
    (&["农夫乐事", "农夫"], "农夫乐事", "Farmer's Delight"),
    (&["灾变"], "灾变", "L_Ender's Cataclysm"),
    (&["冰火传说", "冰与火", "龙"], "冰火传说", "Ice and Fire"),
    (&["拔刀剑"], "拔刀剑", "SlashBlade"),
    (&["宝可梦", "方可梦", "精灵"], "Cobblemon 方可梦", "Cobblemon"),
    (&["天境", "以太"], "天境", "Aether"),
    (&["植物魔法"], "植物魔法", "Botania"),
    (&["通用机械"], "通用机械", "Mekanism"),
    (&["热力膨胀"], "热力膨胀", "Thermal Expansion"),
    (&["工业"], "工业先锋", "Industrial Foregoing"),
    (&["更好的末地"], "更好的末地", "BetterEnd"),
    (&["更好的下界"], "更好的下界", "BetterNether"),
    (&["生物群系"], "超多生物群系", "Biomes O' Plenty"),
    (&["四季"], "静谧四季", "Serene Seasons"),
    (&["遗物"], "奇异遗物", "Artifacts"),
    (&["饰品"], "饰品栏", "Curios"),
    (&["车万女仆", "女仆"], "车万女仆", "Touhou Little Maid"),
    (&["僵尸入侵", "惊变百天", "惊变100天"], "僵尸入侵 100 天", "Zombie Invade"),
    (&["更好的mc"], "Better MC", "Better MC"),
    (&["寄生虫"], "寄生虫", "Scape and Run"),
    (&["无尽贪婪"], "无尽贪婪", "Avaritia"),
    (&["血魔法"], "血魔法", "Blood Magic"),
    (&["神化"], "神化", "Apotheosis"),
    (&["莱特兰"], "莱特兰", "L2Hostility"),
    (&["地城", "地牢"], "YUNG的地牢", "YUNG's Better Dungeons"),
];

fn has_cjk(s: &str) -> bool {
    s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn decode_basic_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&nbsp;", " ")
}

fn match_hot_zh_mods(query: &str) -> Vec<(String, String)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    let mut exact = Vec::new();
    let mut partial = Vec::new();
    for (aliases, zh_name, en_name) in HOT_ZH_MODS {
        let mut matched = false;
        let mut is_strong = false;
        for a in *aliases {
            let al = a.to_lowercase();
            if al == q {
                matched = true;
                is_strong = true;
                break;
            }
            if al.contains(&q) || q.contains(&al) {
                matched = true;
            }
        }
        if matched {
            let pair = ((*zh_name).to_string(), (*en_name).to_string());
            if is_strong {
                exact.push(pair);
            } else {
                partial.push(pair);
            }
        }
    }
    exact.extend(partial);
    exact
}

async fn fetch_mcmod_aliases(query: &str, ptype: &str) -> Vec<(String, String)> {
    let filter = if ptype == "mod" { 1 } else { 0 };
    let url = format!(
        "https://search.mcmod.cn/s?key={}&filter={}&mold=0",
        urlencoding::encode(query),
        filter
    );
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) MYPCL")
        .build()
    {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let html = match client.get(&url).send().await {
        Ok(r) if r.status().is_success() => r.text().await.unwrap_or_default(),
        _ => return Vec::new(),
    };
    let link_re = match Regex::new(r#"www\.mcmod\.cn/class/\d+\.html[^>]*>([\s\S]{0,220}?)</a>"#) {
        Ok(re) => re,
        Err(_) => return Vec::new(),
    };
    let tag_re = Regex::new(r"<[^>]+>").unwrap();
    let paren_re = Regex::new(r"^(.+?)\s*\(([^()]{2,80})\)\s*$").unwrap();
    let prefix_re = Regex::new(r"^\[[^\]]{1,16}\]\s*").unwrap();

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for cap in link_re.captures_iter(&html) {
        let raw = cap.get(1).map(|m| m.as_str()).unwrap_or("");
        if raw.contains("www.mcmod.cn") {
            continue;
        }
        let cleaned = decode_basic_entities(&tag_re.replace_all(raw, ""))
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let cleaned = prefix_re.replace(&cleaned, "").to_string();
        if let Some(pcap) = paren_re.captures(&cleaned) {
            let zh = pcap.get(1).map(|m| m.as_str().trim()).unwrap_or("");
            let en = pcap.get(2).map(|m| m.as_str().trim()).unwrap_or("");
            // Skip if English part isn't mostly ASCII or too short
            if en.len() >= 2 && en.is_ascii() && has_cjk(zh) {
                let key = en.to_lowercase();
                if seen.insert(key) {
                    out.push((zh.to_string(), en.to_string()));
                    if out.len() >= 4 {
                        break;
                    }
                }
            }
        }
    }
    out
}

async fn fetch_modrinth_search(
    client: &reqwest::Client,
    query: &str,
    facets_json: &str,
    offset: u32,
    limit: u32,
    ptype: &str,
) -> Result<(Vec<ModrinthProjectHit>, u64), String> {
    let qs = format!(
        "/search?query={}&facets={}&offset={}&limit={}&index=downloads",
        urlencoding::encode(query),
        urlencoding::encode(facets_json),
        offset,
        limit
    );
    let mut last_err = String::new();
    for base in [MODRINTH_API, MODRINTH_MIRROR_API] {
        let url = format!("{}{}", base, qs);
        match client.get(&url).send().await {
            Ok(res) if res.status().is_success() => {
                let data: serde_json::Value = res.json().await.map_err(|e| e.to_string())?;
                let total_hits = data["total_hits"].as_u64().unwrap_or(0);
                let hits = data["hits"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|h| ModrinthProjectHit {
                        project_id: h["project_id"].as_str().unwrap_or("").to_string(),
                        slug: h["slug"].as_str().unwrap_or("").to_string(),
                        title: h["title"].as_str().unwrap_or("").to_string(),
                        description: h["description"].as_str().unwrap_or("").to_string(),
                        author: h["author"].as_str().unwrap_or("").to_string(),
                        icon_url: h["icon_url"].as_str().map(str::to_string),
                        downloads: h["downloads"].as_u64().unwrap_or(0),
                        categories: h["categories"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|v| v.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default(),
                        versions: h["versions"]
                            .as_array()
                            .map(|a| {
                                a.iter()
                                    .filter_map(|v| v.as_str().map(str::to_string))
                                    .collect()
                            })
                            .unwrap_or_default(),
                        date_modified: h["date_modified"].as_str().map(str::to_string),
                        project_type: h["project_type"]
                            .as_str()
                            .map(str::to_string)
                            .or_else(|| Some(ptype.to_string())),
                    })
                    .collect();
                return Ok((hits, total_hits));
            }
            Ok(res) => {
                last_err = format!("Modrinth 搜索失败（HTTP {}）", res.status().as_u16());
            }
            Err(e) => {
                last_err = format!("Modrinth 搜索失败：{}", e);
            }
        }
    }
    Err(last_err)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinLibraryItem {
    pub id: String,
    pub name: String,
    pub file_path: String,
    pub data_url: String,
    pub size_bytes: u64,
    pub active: bool,
}

pub struct ModsService {
    paths: PortablePaths,
    config_store: Arc<ConfigStore>,
}

impl ModsService {
    pub fn new(paths: PortablePaths, config_store: Arc<ConfigStore>) -> Self {
        Self {
            paths,
            config_store,
        }
    }

    fn get_mods_dir(&self, instance_id: &str) -> PathBuf {
        let game_dir = self.config_store.get().game_dir;
        let indie = Path::new(&game_dir)
            .join("versions")
            .join(instance_id)
            .join("mods");
        let shared = Path::new(&game_dir).join("mods");
        if indie.exists() {
            indie
        } else if shared.exists() {
            shared
        } else {
            indie
        }
    }

    pub async fn search_modrinth(
        &self,
        req: SearchModrinthRequest,
    ) -> Result<ModrinthSearchResult, String> {
        let ptype = match req.project_type.as_deref().map(str::trim) {
            Some("modpack") => "modpack",
            Some("datapack") => "datapack",
            Some("resourcepack") => "resourcepack",
            Some("shader") => "shader",
            _ => "mod",
        };
        let mut facets = vec![vec![format!("project_type:{}", ptype)]];
        if let Some(ver) = req.mc_version.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            facets.push(vec![format!("versions:{}", ver)]);
        }
        if let Some(loader) = req
            .loader
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "vanilla" && *s != "all")
        {
            facets.push(vec![format!("categories:{}", loader.to_ascii_lowercase())]);
        }
        if let Some(cat) = req
            .category
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all")
        {
            facets.push(vec![format!("categories:{}", cat.to_ascii_lowercase())]);
        }
        let facets_json = serde_json::to_string(&facets).unwrap_or_else(|_| "[]".to_string());
        let raw_query = req.query.trim();
        let offset = req.offset.unwrap_or(0);
        let limit = req.limit.unwrap_or(24);
        let client = build_http_client();

        // Fast path for pure English / empty queries
        if raw_query.is_empty() || !has_cjk(raw_query) {
            let (hits, total_hits) =
                fetch_modrinth_search(&client, raw_query, &facets_json, offset, limit, ptype)
                    .await?;
            return Ok(ModrinthSearchResult { hits, total_hits });
        }

        // Dual Chinese -> English resolution (built-in hot dict + live MC百科 lookup)
        let hot_pairs = match_hot_zh_mods(raw_query);
        let mcmod_pairs = fetch_mcmod_aliases(raw_query, ptype).await;

        let mut zh_label_map: HashMap<String, String> = HashMap::new();
        let mut en_queries: Vec<String> = Vec::new();
        let mut seen_q: HashSet<String> = HashSet::new();

        for (zh, en) in hot_pairs.into_iter().chain(mcmod_pairs.into_iter()) {
            let key = en.to_lowercase();
            zh_label_map.entry(key.clone()).or_insert(zh);
            if seen_q.insert(key) && en_queries.len() < 3 {
                en_queries.push(en);
            }
        }

        // Also keep original Chinese query so natively Chinese-titled Modrinth entries appear
        let mut search_tasks = Vec::new();
        for q in &en_queries {
            search_tasks.push(fetch_modrinth_search(&client, q, &facets_json, 0, 12, ptype));
        }
        search_tasks.push(fetch_modrinth_search(
            &client,
            raw_query,
            &facets_json,
            offset,
            limit,
            ptype,
        ));

        let results = join_all(search_tasks).await;
        let mut merged: Vec<ModrinthProjectHit> = Vec::new();
        let mut seen_ids: HashSet<String> = HashSet::new();
        let mut max_total: u64 = 0;
        let mut any_ok = false;
        let mut first_err: Option<String> = None;

        for (idx, res) in results.into_iter().enumerate() {
            match res {
                Ok((mut hits, total)) => {
                    any_ok = true;
                    max_total = max_total.max(total);
                    // Enrich English titles with Chinese name when matching a resolved query
                    if let Some(en_q) = en_queries.get(idx) {
                        let zh_hint = zh_label_map.get(&en_q.to_lowercase()).cloned();
                        for h in &mut hits {
                            if let Some(ref zh) = zh_hint {
                                if !has_cjk(&h.title) {
                                    let tl = h.title.to_lowercase();
                                    let el = en_q.to_lowercase();
                                    if tl == el || tl.contains(&el) || el.contains(&tl) {
                                        h.title = format!("{} ({})", zh, h.title);
                                    }
                                }
                            }
                        }
                    }
                    for h in hits {
                        if seen_ids.insert(h.project_id.clone()) {
                            merged.push(h);
                        }
                    }
                }
                Err(e) => {
                    if first_err.is_none() {
                        first_err = Some(e);
                    }
                }
            }
        }

        if !any_ok {
            return Err(first_err.unwrap_or_else(|| "搜索资源失败".to_string()));
        }

        merged.truncate(limit as usize);
        let total_hits = max_total.max(merged.len() as u64);
        Ok(ModrinthSearchResult {
            hits: merged,
            total_hits,
        })
    }

    pub async fn list_project_versions(
        &self,
        req: ListProjectVersionsRequest,
    ) -> Result<Vec<ModrinthProjectVersion>, String> {
        let mut qs = Vec::new();
        if let Some(ver) = req.mc_version.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            let v = serde_json::to_string(&vec![ver]).unwrap_or_default();
            qs.push(format!("game_versions={}", urlencoding::encode(&v)));
        }
        if let Some(loader) = req
            .loader
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "vanilla" && *s != "all")
        {
            let v = serde_json::to_string(&vec![loader.to_ascii_lowercase()]).unwrap_or_default();
            qs.push(format!("loaders={}", urlencoding::encode(&v)));
        }
        let query_suffix = if qs.is_empty() {
            String::new()
        } else {
            format!("?{}", qs.join("&"))
        };
        let url = format!(
            "{}/project/{}/version{}",
            MODRINTH_API,
            urlencoding::encode(&req.project_id),
            query_suffix
        );

        let client = build_http_client();
        let res = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("获取版本列表失败：{}", e))?;
        if !res.status().is_success() {
            return Err(format!("获取版本列表失败（HTTP {}）", res.status().as_u16()));
        }
        let versions: Vec<serde_json::Value> = res.json().await.map_err(|e| e.to_string())?;
        let out = versions
            .into_iter()
            .filter_map(|v| {
                let files = v["files"].as_array()?;
                let file = files
                    .iter()
                    .find(|f| f["primary"].as_bool().unwrap_or(false))
                    .or_else(|| files.first())?;
                Some(ModrinthProjectVersion {
                    id: v["id"].as_str().unwrap_or("").to_string(),
                    name: v["name"].as_str().unwrap_or("").to_string(),
                    version_number: v["version_number"].as_str().unwrap_or("").to_string(),
                    version_type: v["version_type"].as_str().unwrap_or("release").to_string(),
                    game_versions: v["game_versions"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                        .unwrap_or_default(),
                    loaders: v["loaders"]
                        .as_array()
                        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                        .unwrap_or_default(),
                    date_published: v["date_published"].as_str().unwrap_or("").to_string(),
                    downloads: v["downloads"].as_u64().unwrap_or(0),
                    file_name: file["filename"].as_str().unwrap_or("").to_string(),
                    file_url: file["url"].as_str().unwrap_or("").to_string(),
                    file_size: file["size"].as_u64().unwrap_or(0),
                })
            })
            .take(50)
            .collect();
        Ok(out)
    }

    pub async fn download_resource_file(
        &self,
        req: DownloadResourceRequest,
    ) -> Result<ResourceDownloadResult, String> {
        let safe_name = Path::new(&req.file_name)
            .file_name()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "无效的文件名。".to_string())?
            .to_string();

        let game_dir = self.config_store.get().game_dir;
        let dest_dir = match req.project_type.as_str() {
            "mod" => {
                let inst = req
                    .instance_id
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| "请先选择一个安装了加载器的游戏实例。".to_string())?;
                Path::new(&game_dir).join("versions").join(inst).join("mods")
            }
            "resourcepack" => {
                if let Some(inst) = req.instance_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    let indie = Path::new(&game_dir).join("versions").join(inst).join("resourcepacks");
                    if indie.parent().map(|p| p.join("mods").exists()).unwrap_or(false) {
                        indie
                    } else {
                        Path::new(&game_dir).join("resourcepacks")
                    }
                } else {
                    Path::new(&game_dir).join("resourcepacks")
                }
            }
            "shader" => {
                if let Some(inst) = req.instance_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    let indie = Path::new(&game_dir).join("versions").join(inst).join("shaderpacks");
                    if indie.parent().map(|p| p.join("mods").exists()).unwrap_or(false) {
                        indie
                    } else {
                        Path::new(&game_dir).join("shaderpacks")
                    }
                } else {
                    Path::new(&game_dir).join("shaderpacks")
                }
            }
            "datapack" => Path::new(&game_dir).join("datapacks"),
            _ => Path::new(&self.paths.data_dir).join("modpacks"),
        };

        let dl_client = build_download_client();
        let dl_res = dl_client
            .get(&req.file_url)
            .send()
            .await
            .map_err(|e| format!("下载文件失败：{}", e))?;
        if !dl_res.status().is_success() {
            return Err(format!("下载文件失败（HTTP {}）", dl_res.status().as_u16()));
        }
        let bytes = dl_res.bytes().await.map_err(|e| e.to_string())?;
        fs::create_dir_all(&dest_dir).map_err(|e| e.to_string())?;
        let dest_path = dest_dir.join(&safe_name);
        fs::write(&dest_path, &bytes).map_err(|e| e.to_string())?;
        Ok(ResourceDownloadResult {
            saved_path: dest_path.to_string_lossy().to_string(),
            file_name: safe_name,
        })
    }

    pub async fn install_modrinth_mod(
        &self,
        req: InstallModrinthRequest,
    ) -> Result<ModInstallResult, String> {
        let loader_clean = req
            .loader
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_lowercase);
        if loader_clean.is_none() || loader_clean.as_deref() == Some("vanilla") {
            return Err(
                "纯净原版实例不支持加载 Mod，请先下载并切换到 Fabric / NeoForge / Forge 版本。"
                    .to_string(),
            );
        }
        let mut qs = Vec::new();
        if !req.mc_version.trim().is_empty() {
            let v = serde_json::to_string(&vec![req.mc_version.trim()]).unwrap_or_default();
            qs.push(format!("game_versions={}", urlencoding::encode(&v)));
        }
        if let Some(ref loader) = loader_clean {
            let v = serde_json::to_string(&vec![loader.as_str()]).unwrap_or_default();
            qs.push(format!("loaders={}", urlencoding::encode(&v)));
        }
        let url = format!(
            "{}/project/{}/version?{}",
            MODRINTH_API,
            urlencoding::encode(&req.project_id),
            qs.join("&")
        );

        let client = build_http_client();
        let res = client
            .get(&url)
            .send()
            .await
            .map_err(|e| format!("获取模组版本失败：{}", e))?;
        if !res.status().is_success() {
            return Err(format!("获取模组版本失败（HTTP {}）", res.status().as_u16()));
        }
        let versions: Vec<serde_json::Value> = res.json().await.map_err(|e| e.to_string())?;
        let target = versions
            .first()
            .ok_or_else(|| "该模组暂无匹配当前游戏版本/加载器的文件。".to_string())?;
        let files = target["files"]
            .as_array()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| "该模组暂无可用下载文件。".to_string())?;
        let file = files
            .iter()
            .find(|f| f["primary"].as_bool().unwrap_or(false))
            .unwrap_or(&files[0]);
        let dl_url = file["url"].as_str().unwrap_or("");
        let filename = file["filename"].as_str().unwrap_or("mod.jar").to_string();

        let dl_client = build_download_client();
        let dl_res = dl_client
            .get(dl_url)
            .send()
            .await
            .map_err(|e| format!("下载模组文件失败：{}", e))?;
        if !dl_res.status().is_success() {
            return Err(format!("下载模组文件失败（HTTP {}）", dl_res.status().as_u16()));
        }
        let bytes = dl_res.bytes().await.map_err(|e| e.to_string())?;

        let mods_dir = Path::new(&self.config_store.get().game_dir)
            .join("versions")
            .join(&req.instance_id)
            .join("mods");
        fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;
        fs::write(mods_dir.join(&filename), &bytes).map_err(|e| e.to_string())?;
        Ok(ModInstallResult { file_name: filename })
    }

    pub fn list_local_mods(&self, instance_id: &str) -> Vec<LocalModInfo> {
        let mods_dir = self.get_mods_dir(instance_id);
        let Ok(entries) = fs::read_dir(&mods_dir) else {
            return Vec::new();
        };
        let mut mods = Vec::new();
        for entry in entries.flatten() {
            let file_name = entry.file_name().to_string_lossy().to_string();
            if !file_name.ends_with(".jar") && !file_name.ends_with(".jar.disabled") {
                continue;
            }
            let file_path = entry.path();
            let Ok(meta) = entry.metadata() else {
                continue;
            };
            let modified_at = meta
                .modified()
                .ok()
                .map(|st| DateTime::<Utc>::from(st).to_rfc3339())
                .unwrap_or_default();
            mods.push(LocalModInfo {
                enabled: file_name.ends_with(".jar"),
                file_name,
                file_path: file_path.to_string_lossy().to_string(),
                size_bytes: meta.len(),
                modified_at,
            });
        }
        mods.sort_by(|a, b| a.file_name.cmp(&b.file_name));
        mods
    }

    pub fn toggle_local_mod(&self, instance_id: &str, file_name: &str) -> Vec<LocalModInfo> {
        let mods_dir = self.get_mods_dir(instance_id);
        let current = mods_dir.join(file_name);
        if current.exists() {
            let next_name = if let Some(stripped) = file_name.strip_suffix(".disabled") {
                stripped.to_string()
            } else {
                format!("{}.disabled", file_name)
            };
            let _ = fs::rename(&current, mods_dir.join(next_name));
        }
        self.list_local_mods(instance_id)
    }

    pub fn delete_local_mod(&self, instance_id: &str, file_name: &str) -> Vec<LocalModInfo> {
        let mods_dir = self.get_mods_dir(instance_id);
        let current = mods_dir.join(file_name);
        if current.exists() {
            let _ = fs::remove_file(&current);
        }
        self.list_local_mods(instance_id)
    }

    fn skins_dir(&self) -> PathBuf {
        Path::new(&self.paths.data_dir).join("skins")
    }

    fn safe_skin_name(username: &str) -> String {
        let cleaned: String = username
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
            .collect();
        if cleaned.is_empty() {
            "player".to_string()
        } else {
            cleaned
        }
    }

    fn read_skin_model(&self, safe_name: &str) -> String {
        let meta_path = self.skins_dir().join(format!("{}.model", safe_name));
        fs::read_to_string(meta_path)
            .map(|s| if s.trim() == "slim" { "slim" } else { "default" }.to_string())
            .unwrap_or_else(|_| "default".to_string())
    }

    fn write_csl_config(&self, instance_game_dir: &Path, username: &str, model: &str) -> Result<Option<String>, String> {
        let safe_name = Self::safe_skin_name(username);
        let csl_dir = instance_game_dir.join("CustomSkinLoader");
        let local_skins_dir = csl_dir.join("LocalSkin").join("skins");
        fs::create_dir_all(&local_skins_dir).map_err(|e| e.to_string())?;

        let cfg_model = if model == "slim" { "slim" } else { "default" };
        let cfg = serde_json::json!({
            "version": "14.20",
            "enableDynamicSkull": true,
            "enableTransparentSkin": true,
            "ignoreHttpsCertificate": false,
            "forceLoadAllTextures": false,
            "enableCape": true,
            "threadPoolSize": 2,
            "enableLogStdOut": false,
            "cacheExpiry": 30,
            "forceUpdateSkull": false,
            "enableLocalProfileCache": false,
            "forceDisableCache": false,
            "loadlist": [
                {
                    "name": "LocalSkin",
                    "type": "Legacy",
                    "checkPNG": false,
                    "skin": "LocalSkin/skins/{USERNAME}.png",
                    "model": cfg_model,
                    "cape": "LocalSkin/capes/{USERNAME}.png",
                    "elytra": "LocalSkin/elytra/{USERNAME}.png"
                },
                {
                    "name": "Mojang",
                    "type": "MojangAPI",
                    "apiRoot": "https://api.mojang.com/",
                    "sessionRoot": "https://sessionserver.mojang.com/"
                },
                {
                    "name": "LittleSkin",
                    "type": "CustomSkinAPI",
                    "root": "https://littleskin.cn/csl/"
                }
            ]
        });
        fs::write(
            csl_dir.join("CustomSkinLoader.json"),
            serde_json::to_string_pretty(&cfg).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;

        let src = self.skins_dir().join(format!("{}.png", safe_name));
        if src.exists() {
            let dst = local_skins_dir.join(format!("{}.png", username.trim()));
            fs::copy(&src, &dst).map_err(|e| e.to_string())?;
            return Ok(Some(dst.to_string_lossy().to_string()));
        }
        Ok(None)
    }

    pub fn get_offline_skin(&self, username: &str) -> OfflineSkinInfo {
        let safe = Self::safe_skin_name(username);
        let skin_path = self.skins_dir().join(format!("{}.png", safe));
        let model = self.read_skin_model(&safe);
        if skin_path.exists() {
            if let Ok(bytes) = fs::read(&skin_path) {
                let data_url = format!("data:image/png;base64,{}", BASE64_STD.encode(bytes));
                return OfflineSkinInfo {
                    exists: true,
                    username: username.trim().to_string(),
                    model,
                    data_url: Some(data_url),
                    file_path: Some(skin_path.to_string_lossy().to_string()),
                };
            }
        }
        OfflineSkinInfo {
            exists: false,
            username: username.trim().to_string(),
            model,
            data_url: None,
            file_path: None,
        }
    }

    pub fn set_offline_skin(
        &self,
        username: &str,
        source_path: &str,
        model: &str,
    ) -> Result<OfflineSkinInfo, String> {
        let src = Path::new(source_path);
        if !src.exists() {
            return Err("所选皮肤文件不存在。".to_string());
        }
        let is_png = src
            .extension()
            .and_then(|s| s.to_str())
            .map(|e| e.eq_ignore_ascii_case("png"))
            .unwrap_or(false);
        if !is_png {
            return Err("请选择 PNG 格式的 Minecraft 皮肤文件。".to_string());
        }
        let safe = Self::safe_skin_name(username);
        let dir = self.skins_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let dest = dir.join(format!("{}.png", safe));
        fs::copy(src, &dest).map_err(|e| format!("保存皮肤文件失败：{}", e))?;

        // Keep a copy inside skins/library/ if imported from outside MYPCL/skins/
        let lib_dir = self.skin_library_dir();
        let inside_skins = src
            .canonicalize()
            .ok()
            .zip(dir.canonicalize().ok())
            .map(|(s, d)| s.starts_with(d))
            .unwrap_or(false);
        if !inside_skins {
            if let Ok(bytes) = fs::read(src) {
                let src_hash = format!("{:x}", md5::compute(&bytes));
                let exists_in_lib = fs::read_dir(&lib_dir)
                    .ok()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|e| {
                        fs::read(e.path())
                            .map(|b| format!("{:x}", md5::compute(&b)) == src_hash)
                            .unwrap_or(false)
                    });
                if !exists_in_lib {
                    let fname = src
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("skin.png");
                    let lib_dest = Self::unique_skin_dest(&lib_dir, fname);
                    let _ = fs::write(lib_dest, &bytes);
                }
            }
        }
        let norm_model = if model == "slim" { "slim" } else { "default" };
        fs::write(dir.join(format!("{}.model", safe)), norm_model.as_bytes())
            .map_err(|e| e.to_string())?;

        // Sync automatically into existing instances that already have CustomSkinLoader
        let game_dir = PathBuf::from(self.config_store.get().game_dir);
        if let Ok(entries) = fs::read_dir(game_dir.join("versions")) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.join("CustomSkinLoader").exists() {
                    let _ = self.write_csl_config(&p, username, norm_model);
                }
            }
        }

        Ok(self.get_offline_skin(username))
    }

    pub fn set_offline_skin_model(&self, username: &str, model: &str) -> Result<OfflineSkinInfo, String> {
        let safe = Self::safe_skin_name(username);
        let dir = self.skins_dir();
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let norm_model = if model == "slim" { "slim" } else { "default" };
        fs::write(dir.join(format!("{}.model", safe)), norm_model.as_bytes())
            .map_err(|e| e.to_string())?;
        let game_dir = PathBuf::from(self.config_store.get().game_dir);
        if let Ok(entries) = fs::read_dir(game_dir.join("versions")) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.join("CustomSkinLoader").exists() {
                    let _ = self.write_csl_config(&p, username, norm_model);
                }
            }
        }
        Ok(self.get_offline_skin(username))
    }

    pub fn clear_offline_skin(&self, username: &str) -> OfflineSkinInfo {
        let safe = Self::safe_skin_name(username);
        let dir = self.skins_dir();
        let _ = fs::remove_file(dir.join(format!("{}.png", safe)));
        let _ = fs::remove_file(dir.join(format!("{}.model", safe)));
        OfflineSkinInfo {
            exists: false,
            username: username.trim().to_string(),
            model: "default".to_string(),
            data_url: None,
            file_path: None,
        }
    }

    pub fn skin_library_dir(&self) -> PathBuf {
        let dir = self.skins_dir().join("library");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn get_skin_library_dir(&self) -> String {
        self.skin_library_dir().to_string_lossy().to_string()
    }

    fn unique_skin_dest(dir: &Path, file_name: &str) -> PathBuf {
        let candidate = dir.join(file_name);
        if !candidate.exists() {
            return candidate;
        }
        let stem = Path::new(file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("skin");
        let ext = Path::new(file_name)
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("png");
        for i in 2..999 {
            let next = dir.join(format!("{}_{}.{}", stem, i, ext));
            if !next.exists() {
                return next;
            }
        }
        candidate
    }

    pub fn list_skin_library(&self, username: &str) -> Vec<SkinLibraryItem> {
        let lib_dir = self.skin_library_dir();
        let root_dir = self.skins_dir();
        let safe_user = Self::safe_skin_name(username);
        let active_bytes = fs::read(root_dir.join(format!("{}.png", safe_user))).ok();

        let mut items: Vec<SkinLibraryItem> = Vec::new();
        let mut seen_hashes: std::collections::HashSet<String> = std::collections::HashSet::new();

        let mut push_from_dir = |dir: &Path, prefer_keep_even_if_active: bool| {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            let mut files: Vec<PathBuf> = entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file()
                        && p.extension()
                            .and_then(|s| s.to_str())
                            .map(|ext| ext.eq_ignore_ascii_case("png"))
                            .unwrap_or(false)
                })
                .collect();
            files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

            for path in files {
                let Ok(bytes) = fs::read(&path) else {
                    continue;
                };
                let hash = format!("{:x}", md5::compute(&bytes));
                if !seen_hashes.insert(hash) {
                    continue;
                }
                let file_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("skin.png")
                    .to_string();
                let name = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("skin")
                    .to_string();
                let active = active_bytes
                    .as_ref()
                    .map(|ab| ab == &bytes)
                    .unwrap_or(false);
                if !prefer_keep_even_if_active && active {
                    // Already captured or only show non-library root file if not duplicated
                }
                let data_url = format!("data:image/png;base64,{}", BASE64_STD.encode(&bytes));
                items.push(SkinLibraryItem {
                    id: file_name,
                    name,
                    file_path: path.to_string_lossy().to_string(),
                    data_url,
                    size_bytes: bytes.len() as u64,
                    active,
                });
            }
        };

        // Scan library/ first so user-friendly filenames (e.g. 明日香.png) take priority over mingf.png
        push_from_dir(&lib_dir, true);
        push_from_dir(&root_dir, true);
        items
    }

    pub fn import_skins_to_library(
        &self,
        username: &str,
        source_paths: Vec<String>,
    ) -> Result<Vec<SkinLibraryItem>, String> {
        let lib_dir = self.skin_library_dir();
        for sp in source_paths {
            let src = Path::new(&sp);
            if !src.exists() {
                continue;
            }
            let is_png = src
                .extension()
                .and_then(|s| s.to_str())
                .map(|e| e.eq_ignore_ascii_case("png"))
                .unwrap_or(false);
            if !is_png {
                continue;
            }
            let file_name = src
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("skin.png");
            // Avoid copying the exact same bytes twice
            if let Ok(src_bytes) = fs::read(src) {
                let src_hash = format!("{:x}", md5::compute(&src_bytes));
                let dup = fs::read_dir(&lib_dir)
                    .ok()
                    .into_iter()
                    .flatten()
                    .flatten()
                    .any(|e| {
                        fs::read(e.path())
                            .map(|b| format!("{:x}", md5::compute(&b)) == src_hash)
                            .unwrap_or(false)
                    });
                if dup {
                    continue;
                }
                let dest = Self::unique_skin_dest(&lib_dir, file_name);
                fs::write(&dest, &src_bytes).map_err(|e| format!("导入皮肤失败：{}", e))?;
            }
        }
        Ok(self.list_skin_library(username))
    }

    pub fn delete_skin_from_library(
        &self,
        username: &str,
        file_path: &str,
    ) -> Result<Vec<SkinLibraryItem>, String> {
        let skins_root = self
            .skins_dir()
            .canonicalize()
            .unwrap_or_else(|_| self.skins_dir());
        let target = Path::new(file_path)
            .canonicalize()
            .map_err(|_| "皮肤文件不存在。".to_string())?;
        if !target.starts_with(&skins_root) {
            return Err("只能删除 MYPCL/skins/ 目录内的皮肤文件。".to_string());
        }
        fs::remove_file(&target).map_err(|e| format!("删除皮肤失败：{}", e))?;
        Ok(self.list_skin_library(username))
    }

    pub async fn setup_custom_skin_loader(
        &self,
        instance_id: &str,
        mc_version: &str,
        loader: &str,
        username: &str,
    ) -> Result<SkinSetupResult, String> {
        let loader_low = loader.trim().to_ascii_lowercase();
        if loader_low.is_empty() || loader_low == "vanilla" || loader_low == "unknown" {
            return Err(
                "CustomSkinLoader 属于模组，需要 Fabric / Forge / NeoForge / Quilt 实例。请先在「下载」页安装加载器版本后再一键配置。"
                    .to_string(),
            );
        }

        let safe = Self::safe_skin_name(username);
        let model = self.read_skin_model(&safe);
        let game_dir = PathBuf::from(self.config_store.get().game_dir);
        let inst_dir = game_dir.join("versions").join(instance_id);
        let mods_dir = inst_dir.join("mods");
        fs::create_dir_all(&mods_dir).map_err(|e| e.to_string())?;

        // Check if CustomSkinLoader jar already exists in mods/
        let mut csl_file_name: Option<String> = fs::read_dir(&mods_dir)
            .ok()
            .and_then(|rd| {
                rd.flatten()
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .find(|n| n.to_ascii_lowercase().contains("customskinloader") && n.ends_with(".jar"))
            });

        if csl_file_name.is_none() {
            // Find project via Modrinth search/slug "customskinloader"
            let versions = self
                .list_project_versions(ListProjectVersionsRequest {
                    project_id: "customskinloader".to_string(),
                    mc_version: Some(mc_version.trim().to_string()),
                    loader: Some(loader_low.clone()),
                })
                .await
                .map_err(|e| format!("查询 CustomSkinLoader 失败：{}", e))?;

            let target = versions.into_iter().next().ok_or_else(|| {
                format!(
                    "Modrinth 上暂无适配 MC {}（{}）的 CustomSkinLoader 版本。",
                    mc_version, loader
                )
            })?;
            let dl_res = self
                .download_resource_file(DownloadResourceRequest {
                    project_type: "mod".to_string(),
                    file_url: target.file_url,
                    file_name: target.file_name,
                    instance_id: Some(instance_id.to_string()),
                })
                .await?;
            csl_file_name = Some(dl_res.file_name);
        }

        let synced_skin_path = self.write_csl_config(&inst_dir, username, &model)?;
        let message = if synced_skin_path.is_some() {
            format!("已为「{}」配置 CustomSkinLoader 并同步本地皮肤！", instance_id)
        } else {
            format!("已为「{}」安装并配置 CustomSkinLoader，上传 PNG 皮肤后将自动生效。", instance_id)
        };
        Ok(SkinSetupResult {
            instance_id: instance_id.to_string(),
            csl_file_name,
            synced_skin_path,
            message,
        })
    }
}
