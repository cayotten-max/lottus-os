#pragma once

#include <QObject>
#include <QProcess>
#include <QString>
#include <QVariantList>
#include <QVariantMap>

class UpdateBridge : public QObject {
    Q_OBJECT

    Q_PROPERTY(bool loading READ loading NOTIFY stateChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY stateChanged)
    Q_PROPERTY(bool isLiveIso READ isLiveIso NOTIFY stateChanged)
    Q_PROPERTY(bool hasBtrfsSnapper READ hasBtrfsSnapper NOTIFY stateChanged)
    Q_PROPERTY(bool safeToReboot READ safeToReboot NOTIFY stateChanged)
    Q_PROPERTY(int progress READ progress NOTIFY stateChanged)
    Q_PROPERTY(int totalUpdates READ totalUpdates NOTIFY stateChanged)
    Q_PROPERTY(int actionableUpdates READ actionableUpdates NOTIFY stateChanged)
    Q_PROPERTY(QString statusMessage READ statusMessage NOTIFY stateChanged)
    Q_PROPERTY(QString environmentNotice READ environmentNotice NOTIFY stateChanged)
    Q_PROPERTY(QString rebootGateNotice READ rebootGateNotice NOTIFY stateChanged)
    Q_PROPERTY(QVariantList updateLayers READ updateLayers NOTIFY stateChanged)
    Q_PROPERTY(QVariantList snapshots READ snapshots NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap health READ health NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap preflight READ preflight NOTIFY stateChanged)

public:
    explicit UpdateBridge(QObject *parent = nullptr);
    ~UpdateBridge() override;

    bool loading() const { return m_loading; }
    bool busy() const { return m_busy; }
    bool isLiveIso() const { return m_isLiveIso; }
    bool hasBtrfsSnapper() const { return m_hasBtrfsSnapper; }
    bool safeToReboot() const { return m_safeToReboot; }
    int progress() const { return m_progress; }
    int totalUpdates() const { return m_totalUpdates; }
    int actionableUpdates() const { return m_actionableUpdates; }
    QString statusMessage() const { return m_statusMessage; }
    QString environmentNotice() const { return m_environmentNotice; }
    QString rebootGateNotice() const { return m_rebootGateNotice; }
    QVariantList updateLayers() const { return m_updateLayers; }
    QVariantList snapshots() const { return m_snapshots; }
    QVariantMap health() const { return m_health; }
    QVariantMap preflight() const { return m_preflight; }

    Q_INVOKABLE void refreshAll();
    Q_INVOKABLE void applyLayer(const QString &slug);
    Q_INVOKABLE void upgradeSystemTransactional();
    Q_INVOKABLE void createSnapshot(const QString &description);
    Q_INVOKABLE void rollbackSnapshot(int id);
    Q_INVOKABLE void toggleGpuUnlock(bool enable);
    Q_INVOKABLE void enableX8664V3();
    Q_INVOKABLE void copyHealthReport();
    Q_INVOKABLE void rebootNow();
    Q_INVOKABLE void openLottusStore();

signals:
    void stateChanged();
    void toastMessage(const QString &message, bool isError);

private:
    QString resolveBackendBinary() const;
    void runStreamingCommand(const QStringList &args, const QString &startMessage, bool parseRebootGate);

    bool m_loading = false;
    bool m_busy = false;
    bool m_isLiveIso = false;
    bool m_hasBtrfsSnapper = false;
    bool m_safeToReboot = false;
    int m_progress = 0;
    int m_totalUpdates = 0;
    int m_actionableUpdates = 0;
    QString m_statusMessage = QStringLiteral("Pronto para verificar atualizações e snapshots.");
    QString m_environmentNotice;
    QString m_rebootGateNotice;
    QVariantList m_updateLayers;
    QVariantList m_snapshots;
    QVariantMap m_health;
    QVariantMap m_preflight;
    QProcess *m_activeProcess = nullptr;
};
