#include "WelcomeBridge.h"

#include <QClipboard>
#include <QCoreApplication>
#include <QDesktopServices>
#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QStandardPaths>
#include <QUrl>

WelcomeBridge::WelcomeBridge(QObject *parent) : QObject(parent) {
    m_gamingPro.insert(QStringLiteral("mode"), QStringLiteral("auto"));
    m_gamingPro.insert(QStringLiteral("mode_label"), QStringLiteral("Auto (Desktop + Gaming)"));
    m_gamingPro.insert(QStringLiteral("active_scheduler"), QStringLiteral("scx_lavd"));
    m_gamingPro.insert(QStringLiteral("sched_ext_available"), true);
    m_gamingPro.insert(QStringLiteral("gpu_summary"), QStringLiteral("NVIDIA / Fallback limpo"));
    m_gamingPro.insert(QStringLiteral("gamemode_available"), true);
    m_gamingPro.insert(QStringLiteral("ananicy_conflict_detected"), false);
    m_gamingPro.insert(QStringLiteral("launch_command"), QStringLiteral("lottus-game-run %command%"));
    QVariantMap zram;
    zram.insert(QStringLiteral("algorithm"), QStringLiteral("lz4"));
    zram.insert(QStringLiteral("swappiness"), 100);
    m_gamingPro.insert(QStringLiteral("zram"), zram);
    QVariantMap hwTuning;
    hwTuning.insert(QStringLiteral("compact_badge"),
                    QStringLiteral("CPU x86-64-v3 · NTSYNC · Shader Cache 10 GB · NVMe I/O"));
    m_gamingPro.insert(QStringLiteral("hardware_tuning"), hwTuning);
}

WelcomeBridge::~WelcomeBridge() {
    if (m_activeProcess && m_activeProcess->state() != QProcess::NotRunning) {
        m_activeProcess->terminate();
        m_activeProcess->waitForFinished(1500);
    }
}

QString WelcomeBridge::resolveBackendBinary() const {
    const QString envBin = qEnvironmentVariable("LOTTUS_STORE_BACKEND");
    if (!envBin.isEmpty() && QFile::exists(envBin)) {
        return envBin;
    }
    const QString installed = QStringLiteral("/usr/bin/lottus-store-backend");
    if (QFile::exists(installed)) {
        return installed;
    }
    const QString sibling = QCoreApplication::applicationDirPath() + QStringLiteral("/lottus-store-backend");
    if (QFile::exists(sibling)) {
        return sibling;
    }
    return installed;
}

QString WelcomeBridge::resolveLottusCliBinary() const {
    const QString installed = QStringLiteral("/usr/bin/lottus");
    if (QFile::exists(installed)) {
        return installed;
    }
    const QString sibling = QCoreApplication::applicationDirPath() + QStringLiteral("/lottus");
    if (QFile::exists(sibling)) {
        return sibling;
    }
    return installed;
}

int WelcomeBridge::selectedVideoCount() const {
    int count = 0;
    for (const QVariant &v : m_videoItems) {
        if (m_selectedIds.contains(v.toMap().value(QStringLiteral("id")).toString())) {
            count++;
        }
    }
    return count;
}

int WelcomeBridge::selectedMusicCount() const {
    int count = 0;
    for (const QVariant &v : m_musicItems) {
        if (m_selectedIds.contains(v.toMap().value(QStringLiteral("id")).toString())) {
            count++;
        }
    }
    return count;
}

void WelcomeBridge::normalizeMediaDefaults() {
    QStringList vids;
    for (const QVariant &v : m_videoItems) {
        const QString id = v.toMap().value(QStringLiteral("id")).toString();
        if (m_selectedIds.contains(id)) {
            vids.append(id);
        }
    }
    if (vids.isEmpty()) {
        m_defaultVideo.clear();
    } else if (vids.size() == 1 || !vids.contains(m_defaultVideo)) {
        m_defaultVideo = vids.first();
    }

    QStringList mus;
    for (const QVariant &v : m_musicItems) {
        const QString id = v.toMap().value(QStringLiteral("id")).toString();
        if (m_selectedIds.contains(id)) {
            mus.append(id);
        }
    }
    if (mus.isEmpty()) {
        m_defaultMusic.clear();
    } else if (mus.size() == 1 || !mus.contains(m_defaultMusic)) {
        m_defaultMusic = mus.first();
    }
}

void WelcomeBridge::setTimezone(const QString &tz) {
    if (m_timezone == tz || tz.trimmed().isEmpty()) {
        return;
    }
    m_timezone = tz.trimmed();
    emit stateChanged();
}

void WelcomeBridge::setDefaultVideoPlayer(const QString &id) {
    if (m_defaultVideo == id) {
        return;
    }
    m_defaultVideo = id;
    emit stateChanged();
}

void WelcomeBridge::setDefaultMusicPlayer(const QString &id) {
    if (m_defaultMusic == id) {
        return;
    }
    m_defaultMusic = id;
    emit stateChanged();
}

bool WelcomeBridge::isSelected(const QString &id) const {
    return m_selectedIds.contains(id);
}

void WelcomeBridge::toggleItem(const QString &id) {
    if (m_selectedIds.contains(id)) {
        m_selectedIds.removeAll(id);
    } else {
        m_selectedIds.append(id);
    }
    normalizeMediaDefaults();
    emit stateChanged();
}

void WelcomeBridge::applyPreset(const QString &slug) {
    for (const QVariant &v : m_presets) {
        const QVariantMap p = v.toMap();
        if (p.value(QStringLiteral("slug")).toString() == slug) {
            const QVariantMap prof = p.value(QStringLiteral("profile")).toMap();
            m_selectedIds.clear();
            for (const QVariant &item : prof.value(QStringLiteral("selected_items")).toList()) {
                m_selectedIds.append(item.toString());
            }
            m_defaultVideo = prof.value(QStringLiteral("default_video_player")).toString();
            m_defaultMusic = prof.value(QStringLiteral("default_music_player")).toString();
            normalizeMediaDefaults();
            emit stateChanged();
            refreshPlan();
            emit toastMessage(
                QStringLiteral("Perfil '%1' pré-selecionado — revise as 3 listas antes de aplicar.")
                    .arg(p.value(QStringLiteral("label")).toString()),
                false);
            return;
        }
    }
}

QVariantMap WelcomeBridge::buildProfileMap() const {
    QVariantMap m;
    m.insert(QStringLiteral("schema_version"), 1);
    m.insert(QStringLiteral("timezone"), m_timezone);
    QVariantList sel;
    for (const QString &id : m_selectedIds) {
        sel.append(id);
    }
    m.insert(QStringLiteral("selected_items"), sel);
    m.insert(QStringLiteral("default_video_player"), m_defaultVideo.isEmpty() ? QVariant() : QVariant(m_defaultVideo));
    m.insert(QStringLiteral("default_music_player"), m_defaultMusic.isEmpty() ? QVariant() : QVariant(m_defaultMusic));
    return m;
}

QString WelcomeBridge::writeTempProfileJson() const {
    const QString dir = QStandardPaths::writableLocation(QStandardPaths::TempLocation);
    QDir().mkpath(dir);
    const QString path = dir + QStringLiteral("/lottus-welcome-profile.json");
    QFile f(path);
    if (f.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        const QJsonDocument doc = QJsonDocument::fromVariant(buildProfileMap());
        f.write(doc.toJson(QJsonDocument::Indented));
        f.close();
    }
    return path;
}

void WelcomeBridge::loadCatalog() {
    m_loading = true;
    emit stateChanged();

    auto *proc = new QProcess(this);
    connect(proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, proc](int exitCode, QProcess::ExitStatus) {
                m_loading = false;
                const QByteArray raw = proc->readAllStandardOutput();
                proc->deleteLater();
                if (exitCode == 0) {
                    const QJsonDocument doc = QJsonDocument::fromJson(raw);
                    if (doc.isObject()) {
                        const QJsonObject obj = doc.object();
                        m_isLiveIso = obj.value(QStringLiteral("is_live_iso")).toBool();
                        m_timezones = obj.value(QStringLiteral("timezones")).toArray().toVariantList();
                        m_presets = obj.value(QStringLiteral("presets")).toArray().toVariantList();

                        m_videoItems.clear();
                        m_musicItems.clear();
                        m_gamingItems.clear();
                        m_devAiItems.clear();
                        const QVariantList all = obj.value(QStringLiteral("items")).toArray().toVariantList();
                        for (const QVariant &v : all) {
                            const QString cat = v.toMap().value(QStringLiteral("category")).toString();
                            if (cat == QStringLiteral("media_video")) {
                                m_videoItems.append(v);
                            } else if (cat == QStringLiteral("media_music")) {
                                m_musicItems.append(v);
                            } else if (cat == QStringLiteral("gaming_extra")) {
                                m_gamingItems.append(v);
                            } else if (cat == QStringLiteral("dev_ai")) {
                                m_devAiItems.append(v);
                            }
                        }

                        const QJsonObject gamingProObj = obj.value(QStringLiteral("gaming_pro")).toObject();
                        if (!gamingProObj.isEmpty()) {
                            m_gamingPro = gamingProObj.toVariantMap();
                        }

                        const QJsonObject saved = obj.value(QStringLiteral("saved_profile")).toObject();
                        if (!saved.isEmpty()) {
                            const QString tz = saved.value(QStringLiteral("timezone")).toString();
                            if (!tz.isEmpty()) {
                                m_timezone = tz;
                            }
                            m_selectedIds.clear();
                            for (const QJsonValue &s : saved.value(QStringLiteral("selected_items")).toArray()) {
                                m_selectedIds.append(s.toString());
                            }
                            m_defaultVideo = saved.value(QStringLiteral("default_video_player")).toString();
                            m_defaultMusic = saved.value(QStringLiteral("default_music_player")).toString();
                        }
                        normalizeMediaDefaults();
                    }
                }
                emit stateChanged();
                refreshPlan();
                refreshVisualTheme();
            });
    proc->start(resolveBackendBinary(), {QStringLiteral("welcome-catalog")});
}

void WelcomeBridge::refreshPlan() {
    const QString profilePath = writeTempProfileJson();
    auto *proc = new QProcess(this);
    connect(proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, proc](int exitCode, QProcess::ExitStatus) {
                const QByteArray raw = proc->readAllStandardOutput();
                proc->deleteLater();
                if (exitCode == 0) {
                    const QJsonDocument doc = QJsonDocument::fromJson(raw);
                    if (doc.isObject()) {
                        m_plan = doc.object().toVariantMap();
                        emit stateChanged();
                    }
                }
            });
    proc->start(resolveBackendBinary(),
                {QStringLiteral("welcome-plan"), QStringLiteral("--profile-json"), profilePath});
}

void WelcomeBridge::applyChanges() {
    if (m_busy) {
        return;
    }
    const QString profilePath = writeTempProfileJson();
    m_busy = true;
    m_finished = false;
    m_progress = 5;
    m_statusMessage = QStringLiteral("Iniciando reconciliação do Lottus Welcome...");
    emit stateChanged();

    auto *proc = new QProcess(this);
    m_activeProcess = proc;

    connect(proc, &QProcess::readyReadStandardOutput, this, [this, proc]() {
        while (proc->canReadLine()) {
            const QByteArray line = proc->readLine().trimmed();
            const QJsonDocument doc = QJsonDocument::fromJson(line);
            if (doc.isObject()) {
                const QJsonObject obj = doc.object();
                m_progress = obj.value(QStringLiteral("percent")).toInt(m_progress);
                const QString msg = obj.value(QStringLiteral("message")).toString();
                if (!msg.isEmpty()) {
                    m_statusMessage = msg;
                }
                const QString ev = obj.value(QStringLiteral("event")).toString();
                if (ev == QStringLiteral("done")) {
                    m_finished = true;
                }
                emit stateChanged();
            }
        }
    });

    connect(proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, proc](int exitCode, QProcess::ExitStatus) {
                if (m_activeProcess == proc) {
                    m_activeProcess = nullptr;
                }
                m_busy = false;
                if (exitCode == 0) {
                    m_finished = true;
                    m_progress = 100;
                    emit toastMessage(m_statusMessage, false);
                } else {
                    emit toastMessage(m_statusMessage, true);
                }
                proc->deleteLater();
                emit stateChanged();
                loadCatalog();
            });

    proc->start(resolveBackendBinary(),
                {QStringLiteral("welcome-apply"), QStringLiteral("--profile-json"), profilePath});
}

void WelcomeBridge::cancelApply() {
    if (m_activeProcess && m_activeProcess->state() != QProcess::NotRunning) {
        m_activeProcess->terminate();
        m_statusMessage = QStringLiteral("Operação cancelada pelo usuário.");
        m_busy = false;
        emit stateChanged();
        emit toastMessage(m_statusMessage, false);
    }
}

void WelcomeBridge::skipWelcome() {
    auto *proc = new QProcess(this);
    connect(proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [proc](int, QProcess::ExitStatus) {
                proc->deleteLater();
                QCoreApplication::quit();
            });
    proc->start(resolveBackendBinary(), {QStringLiteral("welcome-skip")});
}

void WelcomeBridge::exportProfile(const QString &pathOrUrl) {
    QString localPath = pathOrUrl;
    if (localPath.startsWith(QStringLiteral("file://"))) {
        localPath = QUrl(localPath).toLocalFile();
    }
    if (localPath.trimmed().isEmpty()) {
        localPath = QStandardPaths::writableLocation(QStandardPaths::ConfigLocation) +
                    QStringLiteral("/lottus/setup-profile.json");
    }
    QDir().mkpath(QFileInfo(localPath).absolutePath());
    QFile f(localPath);
    if (f.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        f.write(QJsonDocument::fromVariant(buildProfileMap()).toJson(QJsonDocument::Indented));
        f.close();
        emit toastMessage(QStringLiteral("Perfil exportado em %1").arg(localPath), false);
    } else {
        emit toastMessage(QStringLiteral("Falha ao exportar perfil em %1").arg(localPath), true);
    }
}

void WelcomeBridge::importProfile(const QString &pathOrUrl) {
    QString localPath = pathOrUrl;
    if (localPath.startsWith(QStringLiteral("file://"))) {
        localPath = QUrl(localPath).toLocalFile();
    }
    if (localPath.trimmed().isEmpty()) {
        localPath = QStandardPaths::writableLocation(QStandardPaths::ConfigLocation) +
                    QStringLiteral("/lottus/setup-profile.json");
    }
    QFile f(localPath);
    if (!f.open(QIODevice::ReadOnly)) {
        emit toastMessage(QStringLiteral("Arquivo de perfil não encontrado: %1").arg(localPath), true);
        return;
    }
    const QJsonDocument doc = QJsonDocument::fromJson(f.readAll());
    f.close();
    if (!doc.isObject()) {
        emit toastMessage(QStringLiteral("JSON inválido em %1").arg(localPath), true);
        return;
    }
    const QJsonObject obj = doc.object();
    const QString tz = obj.value(QStringLiteral("timezone")).toString();
    if (!tz.isEmpty()) {
        m_timezone = tz;
    }
    m_selectedIds.clear();
    for (const QJsonValue &s : obj.value(QStringLiteral("selected_items")).toArray()) {
        m_selectedIds.append(s.toString());
    }
    m_defaultVideo = obj.value(QStringLiteral("default_video_player")).toString();
    m_defaultMusic = obj.value(QStringLiteral("default_music_player")).toString();
    normalizeMediaDefaults();
    emit stateChanged();
    refreshPlan();
    emit toastMessage(QStringLiteral("Perfil importado de %1").arg(localPath), false);
}

void WelcomeBridge::openKScreen() {
    QProcess::startDetached(QStringLiteral("kcmshell6"), {QStringLiteral("kcm_kscreen")});
}

void WelcomeBridge::openUpdateCenter() {
    QProcess::startDetached(QStringLiteral("/usr/bin/lottus-update-center"), {});
}

void WelcomeBridge::openExternalUrl(const QString &url) {
    if (url.startsWith(QStringLiteral("https://"))) {
        QDesktopServices::openUrl(QUrl(url));
    }
}

void WelcomeBridge::setGamingMode(const QString &mode) {
    const QString clean = mode.trimmed().toLower();
    if (clean != QStringLiteral("auto") && clean != QStringLiteral("gaming") &&
        clean != QStringLiteral("balanced")) {
        return;
    }
    auto *proc = new QProcess(this);
    connect(proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, proc, clean](int exitCode, QProcess::ExitStatus) {
                const QByteArray raw = proc->readAllStandardOutput();
                proc->deleteLater();
                if (exitCode == 0) {
                    const QJsonDocument doc = QJsonDocument::fromJson(raw);
                    if (doc.isObject()) {
                        const QJsonObject data = doc.object().value(QStringLiteral("data")).toObject();
                        if (!data.isEmpty()) {
                            m_gamingPro = data.toVariantMap();
                            emit stateChanged();
                            emit toastMessage(
                                QStringLiteral("Modo Lottus Gaming Pro atualizado: %1")
                                    .arg(m_gamingPro.value(QStringLiteral("mode_label")).toString()),
                                false);
                            return;
                        }
                    }
                }
                m_gamingPro.insert(QStringLiteral("mode"), clean);
                emit stateChanged();
                emit toastMessage(
                    QStringLiteral("Modo Gaming Pro '%1' selecionado.").arg(clean), false);
            });
    proc->start(resolveLottusCliBinary(),
                {QStringLiteral("--json"), QStringLiteral("gaming"), QStringLiteral("mode"), clean});
}

void WelcomeBridge::copyGameRunCommand() {
    const QString cmd = m_gamingPro.value(QStringLiteral("launch_command"),
                                          QStringLiteral("lottus-game-run %command%"))
                            .toString();
    if (QClipboard *cb = QGuiApplication::clipboard()) {
        cb->setText(cmd);
        emit toastMessage(QStringLiteral("Comando copiado: %1").arg(cmd), false);
    }
}

void WelcomeBridge::setInitialLiquidGlass(bool enabled) {
    m_visualThemeMode = enabled ? QStringLiteral("liquid-glass") : QStringLiteral("obsidian-solid");
    m_visualThemeSummary = enabled
        ? QStringLiteral("Lottus-LiquidGlass-Obsidian · Blur + Contraste nativos KWin · Direct Scanout intacto")
        : QStringLiteral("Lottus-Obsidian-Solid · Opaco alto contraste (sem blur) · Direct Scanout intacto");
}

void WelcomeBridge::refreshVisualTheme() {
    auto *proc = new QProcess(this);
    connect(proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, proc](int exitCode, QProcess::ExitStatus) {
                const QByteArray raw = proc->readAllStandardOutput();
                proc->deleteLater();
                if (exitCode == 0) {
                    const QJsonDocument doc = QJsonDocument::fromJson(raw);
                    if (doc.isObject()) {
                        const QJsonObject data = doc.object().value(QStringLiteral("data")).toObject();
                        const QString slug = data.value(QStringLiteral("mode_slug")).toString();
                        const QString summary = data.value(QStringLiteral("summary")).toString();
                        if (!slug.isEmpty()) {
                            m_visualThemeMode = slug;
                        }
                        if (!summary.isEmpty()) {
                            m_visualThemeSummary = summary;
                        }
                        emit stateChanged();
                        emit visualThemeModeChanged(liquidGlassEnabled());
                    }
                }
            });
    proc->start(resolveLottusCliBinary(),
                {QStringLiteral("--json"), QStringLiteral("theme"), QStringLiteral("status")});
}

void WelcomeBridge::setVisualThemeMode(const QString &mode) {
    const QString clean = mode.trimmed().toLower();
    if (clean != QStringLiteral("liquid-glass") && clean != QStringLiteral("obsidian-solid")) {
        return;
    }
    auto *proc = new QProcess(this);
    connect(proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, proc, clean](int exitCode, QProcess::ExitStatus) {
                const QByteArray raw = proc->readAllStandardOutput();
                proc->deleteLater();
                if (exitCode == 0) {
                    const QJsonDocument doc = QJsonDocument::fromJson(raw);
                    if (doc.isObject()) {
                        const QJsonObject data = doc.object().value(QStringLiteral("data")).toObject();
                        const QString slug = data.value(QStringLiteral("mode_slug")).toString();
                        const QString summary = data.value(QStringLiteral("summary")).toString();
                        const QString label = data.value(QStringLiteral("mode_label")).toString();
                        if (!slug.isEmpty()) {
                            m_visualThemeMode = slug;
                        }
                        if (!summary.isEmpty()) {
                            m_visualThemeSummary = summary;
                        }
                        emit stateChanged();
                        emit visualThemeModeChanged(liquidGlassEnabled());
                        emit toastMessage(
                            QStringLiteral("Estilo visual aplicado: %1")
                                .arg(label.isEmpty() ? m_visualThemeMode : label),
                            false);
                        return;
                    }
                }
                setInitialLiquidGlass(clean == QStringLiteral("liquid-glass"));
                emit stateChanged();
                emit visualThemeModeChanged(liquidGlassEnabled());
                emit toastMessage(
                    QStringLiteral("Estilo visual '%1' selecionado.").arg(clean), false);
            });
    proc->start(resolveLottusCliBinary(),
                {QStringLiteral("--json"), QStringLiteral("theme"), QStringLiteral("set"), clean});
}
