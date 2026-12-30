#include "UpdateBridge.h"

#include <QClipboard>
#include <QCoreApplication>
#include <QFile>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>

UpdateBridge::UpdateBridge(QObject *parent) : QObject(parent) {}

UpdateBridge::~UpdateBridge() {
    if (m_activeProcess && m_activeProcess->state() != QProcess::NotRunning) {
        m_activeProcess->terminate();
        m_activeProcess->waitForFinished(1500);
    }
}

QString UpdateBridge::resolveBackendBinary() const {
    const QString envBin = qEnvironmentVariable("LOTTUS_STORE_BACKEND");
    if (!envBin.isEmpty() && QFile::exists(envBin)) {
        return envBin;
    }
    const QString installed = QStringLiteral("/usr/bin/lottus-store-backend");
    if (QFile::exists(installed)) {
        return installed;
    }
    return QCoreApplication::applicationDirPath() + QStringLiteral("/lottus-store-backend");
}

void UpdateBridge::refreshAll() {
    m_loading = true;
    emit stateChanged();

    auto *pStatus = new QProcess(this);
    connect(pStatus, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, pStatus](int exitCode, QProcess::ExitStatus) {
                const QByteArray raw = pStatus->readAllStandardOutput();
                pStatus->deleteLater();
                if (exitCode == 0) {
                    const QJsonDocument doc = QJsonDocument::fromJson(raw);
                    if (doc.isObject()) {
                        const QJsonObject obj = doc.object();
                        m_isLiveIso = obj.value(QStringLiteral("is_live_iso")).toBool();
                        m_hasBtrfsSnapper = obj.value(QStringLiteral("has_btrfs_snapper")).toBool();
                        m_snapshots = obj.value(QStringLiteral("snapshots")).toArray().toVariantList();
                        m_health = obj.value(QStringLiteral("health")).toObject().toVariantMap();
                        m_preflight = obj.value(QStringLiteral("preflight")).toObject().toVariantMap();
                    }
                }
                emit stateChanged();
            });
    pStatus->start(resolveBackendBinary(), {QStringLiteral("update-center-status")});

    auto *pUpd = new QProcess(this);
    connect(pUpd, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, pUpd](int exitCode, QProcess::ExitStatus) {
                m_loading = false;
                const QByteArray raw = pUpd->readAllStandardOutput();
                pUpd->deleteLater();
                if (exitCode == 0) {
                    const QJsonDocument doc = QJsonDocument::fromJson(raw);
                    if (doc.isObject()) {
                        const QJsonObject obj = doc.object();
                        m_totalUpdates = obj.value(QStringLiteral("total_updates")).toInt();
                        m_actionableUpdates = obj.value(QStringLiteral("actionable_updates")).toInt();
                        m_environmentNotice = obj.value(QStringLiteral("environment_notice")).toString();
                        m_updateLayers = obj.value(QStringLiteral("layers")).toArray().toVariantList();
                    }
                }
                emit stateChanged();
            });
    pUpd->start(resolveBackendBinary(), {QStringLiteral("updates-check")});
}

void UpdateBridge::runStreamingCommand(const QStringList &args, const QString &startMessage,
                                       bool parseRebootGate) {
    if (m_busy) {
        return;
    }
    m_busy = true;
    m_progress = 8;
    m_statusMessage = startMessage;
    if (parseRebootGate) {
        m_safeToReboot = false;
        m_rebootGateNotice.clear();
    }
    emit stateChanged();

    auto *proc = new QProcess(this);
    m_activeProcess = proc;

    connect(proc, &QProcess::readyReadStandardOutput, this, [this, proc, parseRebootGate]() {
        while (proc->canReadLine()) {
            const QByteArray line = proc->readLine().trimmed();
            const QJsonDocument doc = QJsonDocument::fromJson(line);
            if (!doc.isObject()) {
                continue;
            }
            const QJsonObject obj = doc.object();
            if (obj.contains(QStringLiteral("event"))) {
                m_progress = obj.value(QStringLiteral("percent")).toInt(m_progress);
                const QString msg = obj.value(QStringLiteral("message")).toString();
                if (!msg.isEmpty()) {
                    m_statusMessage = msg;
                }
            } else if (parseRebootGate && obj.contains(QStringLiteral("safe_to_reboot"))) {
                m_safeToReboot = obj.value(QStringLiteral("safe_to_reboot")).toBool();
                m_rebootGateNotice = obj.value(QStringLiteral("summary")).toString();
            }
            emit stateChanged();
        }
    });

    connect(proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), this,
            [this, proc](int exitCode, QProcess::ExitStatus) {
                if (m_activeProcess == proc) {
                    m_activeProcess = nullptr;
                }
                m_busy = false;
                m_progress = 100;
                emit toastMessage(m_statusMessage, exitCode != 0);
                proc->deleteLater();
                emit stateChanged();
                refreshAll();
            });

    proc->start(resolveBackendBinary(), args);
}

void UpdateBridge::applyLayer(const QString &slug) {
    if (slug == QStringLiteral("system")) {
        upgradeSystemTransactional();
        return;
    }
    runStreamingCommand(
        {QStringLiteral("updates-apply"), QStringLiteral("--layer"), slug},
        QStringLiteral("Aplicando atualizações da camada '%1'...").arg(slug), false);
}

void UpdateBridge::upgradeSystemTransactional() {
    runStreamingCommand(
        {QStringLiteral("update-center-upgrade-system")},
        QStringLiteral("Executando Camada 4 (snapshot Btrfs + pacman -Syu + mkinitcpio + DKMS dual-kernel)..."),
        true);
}

void UpdateBridge::createSnapshot(const QString &description) {
    const QString clean = description.trimmed();
    if (clean.isEmpty()) {
        emit toastMessage(QStringLiteral("Informe uma descrição para o snapshot."), true);
        return;
    }
    runStreamingCommand(
        {QStringLiteral("update-center-snapshot-create"), QStringLiteral("--description"), clean},
        QStringLiteral("Criando snapshot manual Btrfs..."), false);
}

void UpdateBridge::rollbackSnapshot(int id) {
    if (id <= 0) {
        return;
    }
    runStreamingCommand(
        {QStringLiteral("update-center-snapshot-rollback"), QStringLiteral("--id"), QString::number(id)},
        QStringLiteral("Preparando rollback para o snapshot #%1...").arg(id), false);
}

void UpdateBridge::toggleGpuUnlock(bool enable) {
    runStreamingCommand(
        {QStringLiteral("update-center-toggle-gpu-unlock"), QStringLiteral("--enable"),
         enable ? QStringLiteral("true") : QStringLiteral("false")},
        enable ? QStringLiteral("Habilitando lottus-gpu-unlock com snapshot Btrfs...")
               : QStringLiteral("Desativando lottus-gpu-unlock (padrão 0) com snapshot Btrfs..."),
        false);
}

void UpdateBridge::enableX8664V3() {
    runStreamingCommand(
        {QStringLiteral("update-center-enable-v3")},
        QStringLiteral("Validando AVX2, criando snapshot Btrfs e habilitando x86-64-v3..."), false);
}

void UpdateBridge::copyHealthReport() {
    const QString report = m_health.value(QStringLiteral("copy_report")).toString();
    if (QClipboard *cb = QGuiApplication::clipboard()) {
        cb->setText(report);
        emit toastMessage(QStringLiteral("Relatório de saúde copiado para a área de transferência."), false);
    }
}

void UpdateBridge::rebootNow() {
    if (!m_safeToReboot) {
        emit toastMessage(QStringLiteral("Reinicio liberado apenas após validação de mkinitcpio + DKMS."), true);
        return;
    }
    QProcess::startDetached(QStringLiteral("systemctl"), {QStringLiteral("reboot")});
}

void UpdateBridge::openLottusStore() {
    QProcess::startDetached(QStringLiteral("/usr/bin/lottus-store"), {});
}
