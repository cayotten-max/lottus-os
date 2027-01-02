#include "AppBoxBridge.h"

#include <QCoreApplication>
#include <QDir>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QUrl>

AppBoxBridge::AppBoxBridge(QObject *parent)
    : QObject(parent)
    , m_backendPath(resolveBackendPath()) {}

QString AppBoxBridge::resolveBackendPath() const {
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

QString AppBoxBridge::normalizeLocalPath(const QString &pathOrUrl) const {
    const QString trimmed = pathOrUrl.trimmed();
    if (trimmed.startsWith(QStringLiteral("file://"))) {
        return QUrl(trimmed).toLocalFile();
    }
    return trimmed;
}

void AppBoxBridge::runJsonQuery(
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

void AppBoxBridge::loadApps() {
    runJsonQuery({QStringLiteral("appbox-list")}, [this](const QByteArray &out, bool ok) {
        if (!ok) {
            return;
        }
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        m_apps = root.value(QStringLiteral("apps")).toArray().toVariantList();
        m_fuseAvailable = root.value(QStringLiteral("fuse_available")).toBool(true);
        emit stateChanged();
    });
}

void AppBoxBridge::inspectFile(const QString &pathOrUrl) {
    const QString localPath = normalizeLocalPath(pathOrUrl);
    if (localPath.isEmpty()) {
        return;
    }
    m_inspecting = true;
    m_statusBanner = QStringLiteral("Inspecionando metadados e ícone de %1 com segurança...")
                         .arg(QFileInfo(localPath).fileName());
    m_statusError = false;
    emit stateChanged();

    runJsonQuery(
        {QStringLiteral("appbox-inspect"), QStringLiteral("--file"), localPath},
        [this, localPath](const QByteArray &out, bool ok) {
            m_inspecting = false;
            if (!ok) {
                const QJsonObject errObj = QJsonDocument::fromJson(out).object();
                const QString msg = errObj.value(QStringLiteral("message")).toString();
                m_statusBanner = msg.isEmpty()
                    ? QStringLiteral("Não foi possível ler '%1' como AppImage ELF válido.")
                          .arg(QFileInfo(localPath).fileName())
                    : msg;
                m_statusError = true;
                m_hasPendingInstall = false;
                emit stateChanged();
                return;
            }
            const QJsonObject root = QJsonDocument::fromJson(out).object();
            if (root.isEmpty()) {
                m_statusBanner = QStringLiteral("Resposta inesperada ao inspecionar o AppImage.");
                m_statusError = true;
                m_hasPendingInstall = false;
                emit stateChanged();
                return;
            }
            m_pendingInspection = root.toVariantMap();
            m_hasPendingInstall = true;
            m_statusBanner = QStringLiteral("AppImage pronto para instalar: %1 (nenhum código foi executado ainda).")
                                 .arg(m_pendingInspection.value(QStringLiteral("name")).toString());
            m_statusError = false;
            emit stateChanged();
        });
}

void AppBoxBridge::inspectFiles(const QVariantList &urls) {
    QStringList valid;
    for (const QVariant &v : urls) {
        const QString p = normalizeLocalPath(v.toString());
        if (!p.isEmpty() && QFileInfo::exists(p)) {
            valid.append(p);
        }
    }
    if (valid.isEmpty()) {
        m_statusBanner = QStringLiteral("Nenhum arquivo local válido detectado ao soltar.");
        m_statusError = true;
        emit stateChanged();
        return;
    }
    const QString first = valid.takeFirst();
    m_pendingQueue.append(valid);
    inspectFile(first);
}

void AppBoxBridge::inspectNextInQueue() {
    if (!m_pendingQueue.isEmpty()) {
        const QString next = m_pendingQueue.takeFirst();
        inspectFile(next);
    }
}

void AppBoxBridge::cancelPending() {
    m_hasPendingInstall = false;
    m_pendingInspection.clear();
    m_statusBanner = QStringLiteral("Instalação cancelada.");
    m_statusError = false;
    emit stateChanged();
    inspectNextInQueue();
}

void AppBoxBridge::installPending(bool moveFile, bool extractAndRun) {
    const QString src = m_pendingInspection.value(QStringLiteral("source_path")).toString();
    if (src.isEmpty() || m_busy) {
        return;
    }
    m_busy = true;
    m_statusBanner = QStringLiteral("Instalando %1 em ~/Applications/...")
                         .arg(m_pendingInspection.value(QStringLiteral("name")).toString());
    m_statusError = false;
    emit stateChanged();

    QStringList args{QStringLiteral("appbox-install"), QStringLiteral("--file"), src};
    if (moveFile) {
        args << QStringLiteral("--move");
    }
    if (extractAndRun) {
        args << QStringLiteral("--extract-and-run");
    }

    runJsonQuery(args, [this](const QByteArray &out, bool ok) {
        m_busy = false;
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        const QString msg = root.value(QStringLiteral("message")).toString();
        if (ok) {
            m_hasPendingInstall = false;
            m_pendingInspection.clear();
            m_statusBanner = msg.isEmpty()
                ? QStringLiteral("AppImage instalado com sucesso no menu do KDE Plasma.")
                : msg;
            m_statusError = false;
        } else {
            m_statusBanner = msg.isEmpty()
                ? QStringLiteral("Falha ao instalar o AppImage.")
                : msg;
            m_statusError = true;
        }
        emit stateChanged();
        loadApps();
        if (ok) {
            inspectNextInQueue();
        }
    });
}

void AppBoxBridge::launchApp(const QString &id) {
    runJsonQuery(
        {QStringLiteral("appbox-launch"), QStringLiteral("--id"), id},
        [this, id](const QByteArray &, bool ok) {
            if (ok) {
                m_statusBanner = QStringLiteral("Abrindo '%1'...").arg(id);
                m_statusError = false;
            } else {
                m_statusBanner = QStringLiteral("Não foi possível iniciar '%1'.").arg(id);
                m_statusError = true;
            }
            emit stateChanged();
        });
}

void AppBoxBridge::removeApp(const QString &id) {
    if (m_busy) {
        return;
    }
    m_busy = true;
    m_statusBanner = QStringLiteral("Removendo '%1', ícone e atalhos...").arg(id);
    m_statusError = false;
    emit stateChanged();

    runJsonQuery(
        {QStringLiteral("appbox-remove"), QStringLiteral("--id"), id},
        [this, id](const QByteArray &out, bool ok) {
            m_busy = false;
            const QJsonObject root = QJsonDocument::fromJson(out).object();
            const QString msg = root.value(QStringLiteral("message")).toString();
            if (ok) {
                m_statusBanner = msg.isEmpty()
                    ? QStringLiteral("'%1' removido completamente sem deixar arquivos órfãos.").arg(id)
                    : msg;
                m_statusError = false;
            } else {
                m_statusBanner = msg.isEmpty()
                    ? QStringLiteral("Falha ao remover '%1'.").arg(id)
                    : msg;
                m_statusError = true;
            }
            emit stateChanged();
            loadApps();
        });
}

void AppBoxBridge::openHarmonizerForApp(const QString &desktopId, const QString &appName) {
    QVariantMap target;
    target.insert(QStringLiteral("desktop_id"), desktopId);
    target.insert(QStringLiteral("name"), appName);
    target.insert(QStringLiteral("backend"), QStringLiteral("auto"));
    target.insert(QStringLiteral("scale"), QStringLiteral("auto"));
    target.insert(QStringLiteral("appearance"), QStringLiteral("auto"));
    target.insert(QStringLiteral("managed_by_lottus"), false);
    m_harmonizerTarget = target;
    m_harmonizerOpen = true;
    m_harmonizerBusy = true;
    emit harmonizerChanged();

    runJsonQuery({QStringLiteral("harmonize-list")}, [this, desktopId](const QByteArray &out, bool ok) {
        m_harmonizerBusy = false;
        if (ok) {
            const QJsonArray arr = QJsonDocument::fromJson(out).object().value(QStringLiteral("apps")).toArray();
            for (const QJsonValue &v : arr) {
                const QJsonObject obj = v.toObject();
                if (obj.value(QStringLiteral("id")).toString() == desktopId) {
                    const QJsonObject prof = obj.value(QStringLiteral("active_profile")).toObject();
                    m_harmonizerTarget.insert(
                        QStringLiteral("backend"),
                        prof.value(QStringLiteral("backend")).toString(QStringLiteral("auto")));
                    m_harmonizerTarget.insert(
                        QStringLiteral("scale"),
                        prof.value(QStringLiteral("scale")).toString(QStringLiteral("auto")));
                    m_harmonizerTarget.insert(
                        QStringLiteral("appearance"),
                        prof.value(QStringLiteral("appearance")).toString(QStringLiteral("auto")));
                    m_harmonizerTarget.insert(
                        QStringLiteral("managed_by_lottus"),
                        obj.value(QStringLiteral("managed_by_lottus")).toBool(false));
                    break;
                }
            }
        }
        emit harmonizerChanged();
    });
}

void AppBoxBridge::closeHarmonizer() {
    m_harmonizerOpen = false;
    emit harmonizerChanged();
}

void AppBoxBridge::applyHarmonizer(
    const QString &desktopId,
    const QString &backend,
    const QString &scale,
    const QString &appearance) {
    m_harmonizerBusy = true;
    emit harmonizerChanged();

    const QStringList args{
        QStringLiteral("harmonize-apply"),
        QStringLiteral("--app"),
        desktopId,
        QStringLiteral("--backend"),
        backend,
        QStringLiteral("--scale"),
        scale,
        QStringLiteral("--appearance"),
        appearance,
    };
    runJsonQuery(args, [this](const QByteArray &out, bool ok) {
        m_harmonizerBusy = false;
        const QJsonObject root = QJsonDocument::fromJson(out).object();
        const QString msg = root.value(QStringLiteral("message")).toString();
        m_statusBanner = ok
            ? (msg.isEmpty() ? QStringLiteral("Perfil do App Harmonizer aplicado!") : msg)
            : (msg.isEmpty() ? QStringLiteral("Falha ao aplicar perfil no App Harmonizer.") : msg);
        m_statusError = !ok;
        if (ok) {
            m_harmonizerOpen = false;
        }
        emit stateChanged();
        emit harmonizerChanged();
        loadApps();
    });
}

void AppBoxBridge::resetHarmonizer(const QString &desktopId) {
    m_harmonizerBusy = true;
    emit harmonizerChanged();

    runJsonQuery(
        {QStringLiteral("harmonize-reset"), QStringLiteral("--app"), desktopId},
        [this](const QByteArray &out, bool ok) {
            m_harmonizerBusy = false;
            const QJsonObject root = QJsonDocument::fromJson(out).object();
            const QString msg = root.value(QStringLiteral("message")).toString();
            m_statusBanner = ok
                ? (msg.isEmpty() ? QStringLiteral("Compatibilidade visual restaurada ao padrão.") : msg)
                : (msg.isEmpty() ? QStringLiteral("Falha ao restaurar perfil padrão.") : msg);
            m_statusError = !ok;
            if (ok) {
                m_harmonizerOpen = false;
            }
            emit stateChanged();
            emit harmonizerChanged();
            loadApps();
        });
}
