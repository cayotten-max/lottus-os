#include "StoreBridge.h"

#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QTimer>

StoreBridge::StoreBridge(QObject *parent)
    : QObject(parent)
    , m_backendPath(resolveBackendPath()) {}

StoreBridge::~StoreBridge() {
    if (m_activeTask != nullptr && m_activeTask->state() != QProcess::NotRunning) {
        m_activeTask->terminate();
        if (!m_activeTask->waitForFinished(1000)) {
            m_activeTask->kill();
        }
    }
}

QString StoreBridge::resolveBackendPath() const {
    const QString envOverride = qEnvironmentVariable("LOTTUS_STORE_BACKEND");
    if (!envOverride.isEmpty() && QFileInfo::exists(envOverride)) {
        return envOverride;
    }
    const QString sibling =
        QDir(QCoreApplication::applicationDirPath()).filePath(QStringLiteral("lottus-store-backend"));
    if (QFileInfo::exists(sibling)) {
        return sibling;
    }
    return QStringLiteral("/usr/bin/lottus-store-backend");
}

void StoreBridge::initialize() {
    loadCatalog();
    loadPopular(1, false);
    loadCategoryBrowse(QStringLiteral("games"), QStringLiteral("all"), 1, false);
    loadInstalled();
    loadGamingStatus(true);
    loadUpdates(true);
    loadHistory();
    loadHarmonizerApps();
}

void StoreBridge::runJsonQuery(
    const QStringList &args,
    const std::function<void(const QByteArray &, bool)> &onDone) {
    auto *proc = new QProcess(this);
    connect(
        proc,
        QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished),
        this,
        [proc, onDone](int exitCode, QProcess::ExitStatus status) {
            const QByteArray out = proc->readAllStandardOutput();
            const bool ok = (status == QProcess::NormalExit && exitCode == 0);
            proc->deleteLater();
            onDone(out, ok);
        });
    connect(proc, &QProcess::errorOccurred, this, [proc, onDone](QProcess::ProcessError) {
        proc->deleteLater();
        onDone(QByteArray(), false);
    });
    proc->start(m_backendPath, args);
}

void StoreBridge::loadCatalog() {
    runJsonQuery({QStringLiteral("catalog")}, [this](const QByteArray &out, bool ok) {
        if (!ok) {
            m_statusBanner = QStringLiteral("Modo offline/local: não foi possível consultar o backend.");
            m_statusError = true;
            emit taskChanged();
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        m_apps = root.value(QStringLiteral("apps")).toArray().toVariantList();
        m_categories = root.value(QStringLiteral("categories")).toArray().toVariantList();
        m_isLiveIso = root.value(QStringLiteral("is_live_iso")).toBool();
        m_hasBtrfsSnapper = root.value(QStringLiteral("has_btrfs_snapper")).toBool();
        m_lottusRepoStatus = root.value(QStringLiteral("lottus_repo_status")).toString(QStringLiteral("coming_soon"));
        m_curatedTotal = root.value(QStringLiteral("curated_total")).toInt(m_apps.size());
        m_localAppstreamApps = root.value(QStringLiteral("local_appstream_apps")).toInt(0);
        emit catalogChanged();
    });
}

void StoreBridge::refreshCatalog() {
    if (m_refreshingCatalog) {
        return;
    }
    m_refreshingCatalog = true;
    m_statusBanner = QStringLiteral("Atualizando catálogo Flathub, AppStream local e avaliações ODRS...");
    m_statusError = false;
    emit catalogChanged();
    emit taskChanged();

    runJsonQuery({QStringLiteral("refresh")}, [this](const QByteArray &out, bool ok) {
        m_refreshingCatalog = false;
        if (ok) {
            const QJsonObject root = QJsonDocument::fromJson(out).object();
            const QString msg = root.value(QStringLiteral("message")).toString();
            if (!msg.isEmpty()) {
                m_statusBanner = msg;
            }
            m_flathubTotalApps = root.value(QStringLiteral("flathub_total_apps")).toInt(m_flathubTotalApps);
            m_localAppstreamApps = root.value(QStringLiteral("local_appstream_apps")).toInt(m_localAppstreamApps);
            m_statusError = false;
        } else {
            m_statusBanner = QStringLiteral("Sem conexão: mantendo catálogo local e cache de ícones.");
            m_statusError = false;
        }
        emit catalogChanged();
        emit popularChanged();
        emit taskChanged();
        loadCatalog();
        loadPopular(1, false);
    });
}

void StoreBridge::loadPopular(int page, bool append) {
    m_popularLoading = true;
    emit popularChanged();

    const QStringList args{
        QStringLiteral("browse"),
        QStringLiteral("--mode"),
        QStringLiteral("popular"),
        QStringLiteral("--page"),
        QString::number(qMax(1, page)),
        QStringLiteral("--per-page"),
        QStringLiteral("18"),
    };
    runJsonQuery(args, [this, append](const QByteArray &out, bool ok) {
        m_popularLoading = false;
        if (!ok) {
            m_popularNotice = QStringLiteral("Modo offline: exibindo vitrine curada local.");
            m_popularHasMore = false;
            emit popularChanged();
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        const QVariantList batch = root.value(QStringLiteral("apps")).toArray().toVariantList();
        if (append) {
            m_popularApps.append(batch);
        } else {
            m_popularApps = batch;
        }
        m_popularPage = root.value(QStringLiteral("page")).toInt(1);
        m_popularTotalPages = root.value(QStringLiteral("total_pages")).toInt(1);
        m_flathubTotalApps = root.value(QStringLiteral("flathub_total_apps")).toInt(m_flathubTotalApps);
        m_localAppstreamApps = root.value(QStringLiteral("local_appstream_apps")).toInt(m_localAppstreamApps);
        m_popularHasMore = root.value(QStringLiteral("has_more")).toBool(false);
        m_popularNotice = root.value(QStringLiteral("notice")).toString();
        emit catalogChanged();
        emit popularChanged();
    });
}

void StoreBridge::loadCategoryBrowse(
    const QString &category,
    const QString &sourceFilter,
    int page,
    bool append) {
    m_categoryLoading = true;
    if (!append) {
        m_categoryNotice = QStringLiteral("Carregando aplicativos da categoria...");
    }
    emit categoryBrowseChanged();

    const QString mode = (sourceFilter == QStringLiteral("arch") || sourceFilter == QStringLiteral("cachyos"))
        ? QStringLiteral("arch")
        : QStringLiteral("category");
    const QStringList args{
        QStringLiteral("browse"),
        QStringLiteral("--mode"),
        mode,
        QStringLiteral("--category"),
        category.isEmpty() ? QStringLiteral("games") : category,
        QStringLiteral("--source"),
        sourceFilter.isEmpty() ? QStringLiteral("all") : sourceFilter,
        QStringLiteral("--page"),
        QString::number(qMax(1, page)),
        QStringLiteral("--per-page"),
        QStringLiteral("24"),
    };
    runJsonQuery(args, [this, append](const QByteArray &out, bool ok) {
        m_categoryLoading = false;
        if (!ok) {
            if (!append) {
                m_categoryApps.clear();
            }
            m_categoryNotice = QStringLiteral("Sem conexão: exibindo apenas itens locais desta categoria.");
            m_categoryHasMore = false;
            emit categoryBrowseChanged();
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        const QVariantList batch = root.value(QStringLiteral("apps")).toArray().toVariantList();
        if (append) {
            m_categoryApps.append(batch);
        } else {
            m_categoryApps = batch;
        }
        m_categoryPage = root.value(QStringLiteral("page")).toInt(1);
        m_categoryTotalPages = root.value(QStringLiteral("total_pages")).toInt(1);
        m_categoryTotalHits = root.value(QStringLiteral("total_hits")).toInt(m_categoryApps.size());
        m_categoryHasMore = root.value(QStringLiteral("has_more")).toBool(false);
        m_categoryNotice = root.value(QStringLiteral("notice")).toString();
        emit categoryBrowseChanged();
    });
}

void StoreBridge::runSearch(
    const QString &query,
    const QString &sourceFilter,
    bool includeAur,
    int page,
    bool append) {
    m_searching = true;
    if (!append) {
        m_searchNotice = QStringLiteral("Buscando no Flathub, Arch/CachyOS e catálogo curado...");
    }
    emit searchChanged();

    QStringList args{
        QStringLiteral("search"),
        QStringLiteral("--query"),
        query,
        QStringLiteral("--source"),
        sourceFilter.isEmpty() ? QStringLiteral("all") : sourceFilter,
        QStringLiteral("--page"),
        QString::number(qMax(1, page)),
        QStringLiteral("--per-page"),
        QStringLiteral("24"),
    };
    if (includeAur) {
        args << QStringLiteral("--include-aur");
    }
    runJsonQuery(args, [this, append](const QByteArray &out, bool ok) {
        m_searching = false;
        if (!ok) {
            if (!append) {
                m_searchResults.clear();
            }
            m_searchNotice = QStringLiteral("Busca indisponível no momento (modo offline).");
            m_searchHasMore = false;
            emit searchChanged();
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        const QVariantList batch = root.value(QStringLiteral("results")).toArray().toVariantList();
        if (append) {
            m_searchResults.append(batch);
        } else {
            m_searchResults = batch;
        }
        m_searchPage = root.value(QStringLiteral("page")).toInt(1);
        m_searchTotalPages = root.value(QStringLiteral("total_pages")).toInt(1);
        m_searchHasMore = root.value(QStringLiteral("has_more")).toBool(false);
        m_searchNotice = root.value(QStringLiteral("notice")).toString();
        emit searchChanged();
    });
}

void StoreBridge::openAppDetail(const QVariantMap &appCard) {
    const QString fpId = appCard.value(QStringLiteral("flatpak_id")).toString();
    const QString pacPkg = appCard.value(QStringLiteral("pacman_pkg")).toString();
    const QString aurPkg = appCard.value(QStringLiteral("aur_pkg")).toString();
    QString source = appCard.value(QStringLiteral("primary_source")).toString();
    if (source.isEmpty()) {
        source = !fpId.isEmpty() ? QStringLiteral("flatpak") : QStringLiteral("pacman");
    }
    QString id = appCard.value(QStringLiteral("id")).toString();
    if (source == QStringLiteral("flatpak") && !fpId.isEmpty()) {
        id = fpId;
    } else if (source == QStringLiteral("pacman") && !pacPkg.isEmpty()) {
        id = pacPkg;
    } else if (source == QStringLiteral("aur") && !aurPkg.isEmpty()) {
        id = aurPkg;
    }

    // Populate instant preview while full metadata, screenshots & ODRS reviews load asynchronously
    QVariantMap preview;
    preview.insert(QStringLiteral("id"), id);
    preview.insert(QStringLiteral("name"), appCard.value(QStringLiteral("name")));
    preview.insert(QStringLiteral("summary"), appCard.value(QStringLiteral("summary")));
    preview.insert(QStringLiteral("description"), appCard.value(QStringLiteral("summary")));
    preview.insert(QStringLiteral("developer"), appCard.value(QStringLiteral("developer")));
    preview.insert(QStringLiteral("version"), appCard.value(QStringLiteral("version"), QStringLiteral("Carregando...")));
    preview.insert(QStringLiteral("license"), QStringLiteral("Carregando..."));
    preview.insert(QStringLiteral("download_size"), QStringLiteral("—"));
    preview.insert(QStringLiteral("installed_size"), QStringLiteral("—"));
    preview.insert(QStringLiteral("icon_path"), appCard.value(QStringLiteral("icon_path")));
    preview.insert(QStringLiteral("rating_label"), appCard.value(QStringLiteral("rating_label"), QStringLiteral("Sem avaliações")));
    preview.insert(QStringLiteral("screenshots"), QVariantList());
    preview.insert(QStringLiteral("reviews"), QVariantList());
    preview.insert(QStringLiteral("available_sources"), QVariantList());
    preview.insert(QStringLiteral("active_source"), source);
    preview.insert(QStringLiteral("active_id"), id);
    preview.insert(QStringLiteral("installed"), appCard.value(QStringLiteral("installed"), false));
    preview.insert(QStringLiteral("protected"), appCard.value(QStringLiteral("protected"), false));

    m_detailData = preview;
    m_detailVisible = true;
    m_detailLoading = true;
    emit detailChanged();

    QStringList args{
        QStringLiteral("detail"),
        QStringLiteral("--source"),
        source,
        QStringLiteral("--id"),
        id,
    };
    if (!fpId.isEmpty()) {
        args << QStringLiteral("--flatpak-id") << fpId;
    }
    if (!pacPkg.isEmpty()) {
        args << QStringLiteral("--pacman-pkg") << pacPkg;
    }

    runJsonQuery(args, [this](const QByteArray &out, bool ok) {
        m_detailLoading = false;
        if (ok) {
            const QJsonObject root = QJsonDocument::fromJson(out).object();
            if (!root.isEmpty()) {
                m_detailData = root.toVariantMap();
            }
        }
        emit detailChanged();
    });
}

void StoreBridge::closeAppDetail() {
    m_detailVisible = false;
    m_detailLoading = false;
    emit detailChanged();
}

void StoreBridge::loadInstalled() {
    runJsonQuery({QStringLiteral("installed")}, [this](const QByteArray &out, bool ok) {
        if (!ok) {
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        m_installedApps = root.value(QStringLiteral("apps")).toArray().toVariantList();
        m_installedRunners = root.value(QStringLiteral("runners")).toArray().toVariantList();
        emit installedChanged();
    });
}

void StoreBridge::loadGamingStatus(bool online) {
    m_gamingLoading = true;
    emit gamingChanged();

    QStringList args{QStringLiteral("gaming-status")};
    if (!online) {
        args << QStringLiteral("--offline");
    }
    runJsonQuery(args, [this](const QByteArray &out, bool ok) {
        m_gamingLoading = false;
        if (!ok) {
            m_gamingNotice = QStringLiteral("Não foi possível consultar releases de Proton no momento.");
            emit gamingChanged();
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        m_gamingStack = root.value(QStringLiteral("stack")).toObject().toVariantMap();
        m_launchers = root.value(QStringLiteral("launchers")).toArray().toVariantList();
        m_geProtonReleases = root.value(QStringLiteral("ge_proton_releases")).toArray().toVariantList();
        m_protonCachyosReleases = root.value(QStringLiteral("proton_cachyos_releases")).toArray().toVariantList();
        m_gamingNotice = root.value(QStringLiteral("notice")).toString();
        emit gamingChanged();
    });
}

void StoreBridge::loadUpdates(bool online) {
    m_updatesLoading = true;
    emit updatesChanged();

    QStringList args{QStringLiteral("updates-check")};
    if (!online) {
        args << QStringLiteral("--offline");
    }
    runJsonQuery(args, [this](const QByteArray &out, bool ok) {
        m_updatesLoading = false;
        if (!ok) {
            m_updateNotice = QStringLiteral("Verificação offline — conecte-se à internet para checar atualizações.");
            emit updatesChanged();
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        m_updateLayers = root.value(QStringLiteral("layers")).toArray().toVariantList();
        m_totalUpdates = root.value(QStringLiteral("total_updates")).toInt();
        m_actionableUpdates = root.value(QStringLiteral("actionable_updates")).toInt();
        m_updateNotice = root.value(QStringLiteral("environment_notice")).toString();
        emit updatesChanged();
    });
}

void StoreBridge::loadHistory() {
    runJsonQuery({QStringLiteral("history")}, [this](const QByteArray &out, bool ok) {
        if (!ok) {
            return;
        }
        m_updateHistory = QJsonDocument::fromJson(out).array().toVariantList();
        emit historyChanged();
    });
}

void StoreBridge::loadHarmonizerApps() {
    m_harmonizerLoading = true;
    emit harmonizerChanged();

    runJsonQuery({QStringLiteral("harmonize-list")}, [this](const QByteArray &out, bool ok) {
        m_harmonizerLoading = false;
        if (!ok) {
            m_harmonizerNotice = QStringLiteral("Não foi possível carregar os aplicativos instalados.");
            emit harmonizerChanged();
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        m_harmonizerApps = root.value(QStringLiteral("apps")).toArray().toVariantList();
        m_harmonizerManagedCount = root.value(QStringLiteral("managed_count")).toInt(0);
        m_harmonizerCuratedCount = root.value(QStringLiteral("curated_count")).toInt(0);
        m_harmonizerNotice = QStringLiteral("%1 aplicativo(s) detectado(s) • %2 harmonizado(s)")
            .arg(m_harmonizerApps.size())
            .arg(m_harmonizerManagedCount);
        emit harmonizerChanged();
    });
}

void StoreBridge::applyHarmonizerProfile(
    const QString &appId,
    const QString &backend,
    const QString &scale,
    const QString &appearance) {
    m_harmonizerLoading = true;
    emit harmonizerChanged();

    const QStringList args{
        QStringLiteral("harmonize-apply"),
        QStringLiteral("--app"),
        appId,
        QStringLiteral("--backend"),
        backend,
        QStringLiteral("--scale"),
        scale,
        QStringLiteral("--appearance"),
        appearance,
    };
    runJsonQuery(args, [this, appId](const QByteArray &out, bool ok) {
        m_harmonizerLoading = false;
        if (ok) {
            const QJsonObject root = QJsonDocument::fromJson(out).object();
            const QString msg = root.value(QStringLiteral("message")).toString();
            m_statusBanner = msg.isEmpty()
                ? QStringLiteral("Perfil visual aplicado para %1.").arg(appId)
                : msg;
            m_statusError = false;
        } else {
            m_statusBanner = QStringLiteral("Não foi possível aplicar perfil visual para %1.").arg(appId);
            m_statusError = true;
        }
        emit taskChanged();
        loadHarmonizerApps();
    });
}

void StoreBridge::resetHarmonizerProfile(const QString &appId) {
    m_harmonizerLoading = true;
    emit harmonizerChanged();

    const QStringList args{
        QStringLiteral("harmonize-reset"),
        QStringLiteral("--app"),
        appId,
    };
    runJsonQuery(args, [this, appId](const QByteArray &out, bool ok) {
        m_harmonizerLoading = false;
        if (ok) {
            const QJsonObject root = QJsonDocument::fromJson(out).object();
            const QString msg = root.value(QStringLiteral("message")).toString();
            m_statusBanner = msg.isEmpty()
                ? QStringLiteral("Padrão restaurado para %1.").arg(appId)
                : msg;
            m_statusError = false;
        } else {
            m_statusBanner = QStringLiteral("Não foi possível restaurar o padrão de %1.").arg(appId);
            m_statusError = true;
        }
        emit taskChanged();
        loadHarmonizerApps();
    });
}

void StoreBridge::handleStreamLine(const QByteArray &line) {
    const QByteArray trimmed = line.trimmed();
    if (trimmed.isEmpty()) {
        return;
    }
    const QJsonDocument doc = QJsonDocument::fromJson(trimmed);
    if (!doc.isObject()) {
        return;
    }
    const QJsonObject obj = doc.object();
    const QString ev = obj.value(QStringLiteral("event")).toString();
    m_taskProgress = obj.value(QStringLiteral("percent")).toInt(m_taskProgress);
    const QString msg = obj.value(QStringLiteral("message")).toString();
    if (!msg.isEmpty()) {
        m_taskMessage = msg;
        m_statusBanner = msg;
    }
    m_statusError = (ev == QStringLiteral("error"));
    emit taskChanged();
}

void StoreBridge::startStreamingTask(const QStringList &args, const QString &initialMessage) {
    if (m_busy) {
        m_statusBanner = QStringLiteral("Já existe uma instalação ou atualização em andamento.");
        m_statusError = false;
        emit taskChanged();
        return;
    }

    m_busy = true;
    m_cancelled = false;
    m_taskProgress = 5;
    m_taskMessage = initialMessage;
    m_statusBanner = initialMessage;
    m_statusError = false;
    m_streamBuffer.clear();
    emit taskChanged();

    m_activeTask = new QProcess(this);
    connect(m_activeTask, &QProcess::readyReadStandardOutput, this, [this]() {
        if (m_activeTask == nullptr) {
            return;
        }
        m_streamBuffer.append(m_activeTask->readAllStandardOutput());
        int nl = m_streamBuffer.indexOf('\n');
        while (nl != -1) {
            const QByteArray line = m_streamBuffer.left(nl);
            m_streamBuffer.remove(0, nl + 1);
            handleStreamLine(line);
            nl = m_streamBuffer.indexOf('\n');
        }
    });

    connect(
        m_activeTask,
        QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished),
        this,
        [this](int exitCode, QProcess::ExitStatus status) {
            if (!m_streamBuffer.trimmed().isEmpty()) {
                handleStreamLine(m_streamBuffer);
                m_streamBuffer.clear();
            }
            const QString stderrText =
                m_activeTask != nullptr ? QString::fromUtf8(m_activeTask->readAllStandardError()).trimmed() : QString();
            if (m_activeTask != nullptr) {
                m_activeTask->deleteLater();
                m_activeTask = nullptr;
            }
            m_busy = false;
            if (m_cancelled) {
                m_statusBanner = QStringLiteral("Operação cancelada pelo usuário.");
                m_statusError = false;
            } else if (status != QProcess::NormalExit || exitCode != 0) {
                if (!m_statusError) {
                    m_statusBanner = stderrText.isEmpty()
                        ? QStringLiteral("A operação terminou com erro (código %1).").arg(exitCode)
                        : stderrText;
                }
                m_statusError = true;
            } else {
                m_taskProgress = 100;
            }
            emit taskChanged();
            loadCatalog();
            loadInstalled();
            loadGamingStatus(true);
            loadUpdates(true);
            loadHistory();
        });

    m_activeTask->start(m_backendPath, args);
}

void StoreBridge::installApp(const QString &source, const QString &id) {
    startStreamingTask(
        {QStringLiteral("install"), QStringLiteral("--source"), source, QStringLiteral("--id"), id},
        QStringLiteral("Preparando instalação de %1...").arg(id));
}

void StoreBridge::removeApp(const QString &source, const QString &id) {
    startStreamingTask(
        {QStringLiteral("remove"), QStringLiteral("--source"), source, QStringLiteral("--id"), id},
        QStringLiteral("Removendo %1...").arg(id));
}

void StoreBridge::launchApp(const QString &source, const QString &id) {
    QProcess::startDetached(
        m_backendPath,
        {QStringLiteral("launch"), QStringLiteral("--source"), source, QStringLiteral("--id"), id});
    m_statusBanner = QStringLiteral("Abrindo %1...").arg(id);
    m_statusError = false;
    emit taskChanged();
}

void StoreBridge::installRunner(const QString &family, const QString &tag, const QString &launcher) {
    startStreamingTask(
        {
            QStringLiteral("runner-install"),
            QStringLiteral("--family"),
            family,
            QStringLiteral("--tag"),
            tag,
            QStringLiteral("--launcher"),
            launcher,
        },
        QStringLiteral("Baixando %1 para %2...").arg(tag, launcher));
}

void StoreBridge::removeRunner(const QString &launcher, const QString &name) {
    startStreamingTask(
        {
            QStringLiteral("runner-remove"),
            QStringLiteral("--launcher"),
            launcher,
            QStringLiteral("--name"),
            name,
        },
        QStringLiteral("Removendo runner %1...").arg(name));
}

void StoreBridge::applyUpdates(const QString &layer) {
    startStreamingTask(
        {QStringLiteral("updates-apply"), QStringLiteral("--layer"), layer},
        QStringLiteral("Aplicando atualizações (%1)...").arg(layer));
}

void StoreBridge::openUpdateCenter() {
    QProcess::startDetached(QStringLiteral("/usr/bin/lottus-update-center"), {});
}

void StoreBridge::openAppBox() {
    QProcess::startDetached(QStringLiteral("/usr/bin/lottus-appbox"), {});
}

void StoreBridge::cancelActiveTask() {
    if (m_activeTask == nullptr || m_activeTask->state() == QProcess::NotRunning) {
        return;
    }
    m_cancelled = true;
    m_taskMessage = QStringLiteral("Cancelando operação em andamento...");
    emit taskChanged();
    QProcess *target = m_activeTask;
    target->terminate();
    QTimer::singleShot(1500, target, [target]() {
        if (target->state() != QProcess::NotRunning) {
            target->kill();
        }
    });
}
