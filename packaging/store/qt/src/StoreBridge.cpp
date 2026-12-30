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
    loadInstalled();
    loadGamingStatus(true);
    loadUpdates(true);
    loadHistory();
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
        emit catalogChanged();
    });
}

void StoreBridge::runSearch(const QString &query, const QString &sourceFilter) {
    m_searching = true;
    m_searchNotice = QStringLiteral("Buscando no catálogo, Flathub e repositórios Arch/CachyOS...");
    emit searchChanged();

    const QStringList args{
        QStringLiteral("search"),
        QStringLiteral("--query"),
        query,
        QStringLiteral("--source"),
        sourceFilter.isEmpty() ? QStringLiteral("all") : sourceFilter,
    };
    runJsonQuery(args, [this](const QByteArray &out, bool ok) {
        m_searching = false;
        if (!ok) {
            m_searchResults.clear();
            m_searchNotice = QStringLiteral("Busca indisponível no momento (modo offline).");
            emit searchChanged();
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        m_searchResults = root.value(QStringLiteral("results")).toArray().toVariantList();
        m_searchNotice = root.value(QStringLiteral("notice")).toString();
        emit searchChanged();
    });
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
