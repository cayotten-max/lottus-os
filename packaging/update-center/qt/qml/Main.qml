import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// LottusOS 1.0 Obsidian — Lottus Update Center (Native KWin/Aurorae Chrome, Big Sur Purple, PT-BR)
ApplicationWindow {
    id: win
    visible: !smokeTestMode
    width: 1080
    height: 700
    minimumWidth: 880
    minimumHeight: 580
    title: "Lottus Update Center"
    color: "#0B0714"

    property int activeTab: 0
    property string toastText: ""
    property bool toastError: false
    property int pendingRollbackId: -1

    Connections {
        target: updateBridge
        function onToastMessage(msg, isErr) {
            win.toastText = msg
            win.toastError = isErr
            toastTimer.restart()
        }
    }

    Timer {
        id: toastTimer
        interval: 6000
        onTriggered: win.toastText = ""
    }

    // Explicit confirmation dialogs for opt-in advanced cards & rollback
    Dialog {
        id: gpuUnlockDialog
        title: "Confirmar alteração de lottus-gpu-unlock (Avançado)"
        modal: true
        anchors.centerIn: parent
        standardButtons: Dialog.Ok | Dialog.Cancel
        property bool targetEnable: false
        onAccepted: updateBridge.toggleGpuUnlock(targetEnable)
        contentItem: Text {
            width: 460
            wrapMode: Text.WordWrap
            color: "#F5F0FF"
            text: gpuUnlockDialog.targetEnable
                ? "ATENÇÃO: lottus-gpu-unlock é um módulo opt-in avançado (padrão 0). Um snapshot Btrfs automático será criado antes de gravar lottus.gpu_unlock=1 no GRUB. Deseja continuar?"
                : "Um snapshot Btrfs será criado antes de restaurar o padrão seguro lottus.gpu_unlock=0 no GRUB. Deseja continuar?"
        }
    }

    Dialog {
        id: v3Dialog
        title: "Confirmar ativação de repositórios x86-64-v3 (Opt-in)"
        modal: true
        anchors.centerIn: parent
        standardButtons: Dialog.Ok | Dialog.Cancel
        onAccepted: updateBridge.enableX8664V3()
        contentItem: Text {
            width: 460
            wrapMode: Text.WordWrap
            color: "#F5F0FF"
            text: "O LottusOS executará `lottus-enable-x86-64-v3 --dry-run` para confirmar suporte AVX2 na sua CPU, criará um snapshot Btrfs automático e ativará [cachyos-v3]. Deseja prosseguir?"
        }
    }

    Dialog {
        id: rollbackDialog
        title: "Confirmar Rollback Btrfs (Snapper)"
        modal: true
        anchors.centerIn: parent
        standardButtons: Dialog.Ok | Dialog.Cancel
        onAccepted: {
            if (win.pendingRollbackId > 0) {
                updateBridge.rollbackSnapshot(win.pendingRollbackId)
            }
        }
        contentItem: Text {
            width: 460
            wrapMode: Text.WordWrap
            color: "#F5F0FF"
            text: "Preparar rollback do sistema raiz para o snapshot #" + win.pendingRollbackId + " via `snapper rollback`? Recomendamos primeiro testar o snapshot diretamente pelo menu GRUB (`LottusOS Snapshots`) antes de efetivar."
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Top Bar (NO fake window buttons — native KWin/Aurorae chrome handles XIA on right)
        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 68
            color: "#130D21"

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 20
                anchors.rightMargin: 20
                spacing: 12

                ColumnLayout {
                    spacing: 2
                    Text {
                        text: "Lottus Update Center"
                        color: "#F5F0FF"
                        font.pixelSize: 18
                        font.bold: true
                    }
                    Text {
                        text: updateBridge.isLiveIso
                            ? "Modo Live ISO • Camadas de usuário ativas (Base/Snapshots no sistema instalado)"
                            : (updateBridge.hasBtrfsSnapper
                                ? "Sistema Instalado • Btrfs + Snapper + grub-btrfs ativos"
                                : "Sistema Instalado • Pronto para atualizações em 4 camadas")
                        color: "#A998CF"
                        font.pixelSize: 11
                    }
                }

                Item { Layout.fillWidth: true }

                Repeater {
                    model: ["Atualizações (4 Camadas)", "Pontos de Restauração", "Saúde & Avançado"]
                    delegate: Button {
                        required property int index
                        required property string modelData
                        text: modelData
                        implicitHeight: 34
                        leftPadding: 14
                        rightPadding: 14
                        onClicked: win.activeTab = index
                        background: Rectangle {
                            radius: 9
                            color: win.activeTab === index ? "#8B5CF6" : (parent.hovered ? "#2A1E4A" : "#1B1330")
                            border.color: win.activeTab === index ? "#C4B5FD" : "#352459"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: win.activeTab === index ? "#FFFFFF" : "#D8C8FA"
                            font.pixelSize: 12
                            font.bold: true
                        }
                    }
                }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: "#2A1E47"
            }
        }

        StackLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: win.activeTab

            // TAB 1: Atualizações (4 Camadas)
            ScrollView {
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    width: parent.width - 36
                    x: 18
                    y: 18
                    spacing: 14

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                text: "Atualizações em 4 Camadas"
                                color: "#F5F0FF"
                                font.pixelSize: 20
                                font.bold: true
                            }
                            Text {
                                text: updateBridge.totalUpdates > 0
                                    ? (updateBridge.totalUpdates + " pendência(s) • " + updateBridge.actionableUpdates + " aplicável(is) agora")
                                    : "Tudo em dia nas 4 camadas monitoradas."
                                color: "#B9A8DC"
                                font.pixelSize: 12
                            }
                        }

                        Button {
                            text: updateBridge.loading ? "Verificando..." : "Verificar"
                            enabled: !updateBridge.loading && !updateBridge.busy
                            implicitHeight: 34
                            leftPadding: 14
                            rightPadding: 14
                            onClicked: updateBridge.refreshAll()
                            background: Rectangle { radius: 9; color: parent.hovered ? "#2B1E4D" : "#1E1438"; border.color: "#4B357D" }
                            contentItem: Text { text: parent.text; color: "#F5F0FF"; font.pixelSize: 12; font.bold: true }
                        }

                        Button {
                            text: "Abrir Lottus Store"
                            implicitHeight: 34
                            leftPadding: 14
                            rightPadding: 14
                            onClicked: updateBridge.openLottusStore()
                            background: Rectangle { radius: 9; color: parent.hovered ? "#2B1E4D" : "#1E1438"; border.color: "#4B357D" }
                            contentItem: Text { text: parent.text; color: "#E9D5FF"; font.pixelSize: 12; font.bold: true }
                        }

                        Button {
                            visible: updateBridge.safeToReboot
                            text: "Reiniciar agora"
                            implicitHeight: 34
                            leftPadding: 16
                            rightPadding: 16
                            onClicked: updateBridge.rebootNow()
                            background: Rectangle { radius: 9; color: "#15803D"; border.color: "#34D399" }
                            contentItem: Text { text: parent.text; color: "#FFFFFF"; font.pixelSize: 12; font.bold: true }
                        }
                    }

                    // Environment & Reboot Gate Banner
                    Rectangle {
                        Layout.fillWidth: true
                        radius: 12
                        color: updateBridge.isLiveIso ? "#23173B" : "#122926"
                        border.color: updateBridge.isLiveIso ? "#8B5CF6" : "#34D399"
                        implicitHeight: envTxt.implicitHeight + 20
                        Text {
                            id: envTxt
                            anchors.fill: parent
                            anchors.margins: 10
                            text: updateBridge.environmentNotice
                            color: updateBridge.isLiveIso ? "#E9D5FF" : "#A7F3D0"
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                        }
                    }

                    Rectangle {
                        visible: updateBridge.rebootGateNotice.length > 0
                        Layout.fillWidth: true
                        radius: 12
                        color: updateBridge.safeToReboot ? "#122926" : "#451526"
                        border.color: updateBridge.safeToReboot ? "#34D399" : "#FB7185"
                        implicitHeight: gateTxt.implicitHeight + 20
                        Text {
                            id: gateTxt
                            anchors.fill: parent
                            anchors.margins: 10
                            text: updateBridge.rebootGateNotice
                            color: updateBridge.safeToReboot ? "#A7F3D0" : "#FFE4E6"
                            font.pixelSize: 12
                            font.bold: true
                            wrapMode: Text.WordWrap
                        }
                    }

                    // 4 Layers
                    Repeater {
                        model: updateBridge.updateLayers
                        delegate: Rectangle {
                            id: layerCard
                            required property var modelData
                            Layout.fillWidth: true
                            radius: 14
                            color: "#130D21"
                            border.color: "#2A1E47"
                            implicitHeight: lCol.implicitHeight + 24

                            ColumnLayout {
                                id: lCol
                                anchors.fill: parent
                                anchors.margins: 12
                                spacing: 8
                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 10
                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2
                                        Text {
                                            text: layerCard.modelData.title
                                            color: "#F5F0FF"
                                            font.pixelSize: 15
                                            font.bold: true
                                        }
                                        Text {
                                            text: layerCard.modelData.subtitle
                                            color: "#A998CF"
                                            font.pixelSize: 12
                                            wrapMode: Text.WordWrap
                                            Layout.fillWidth: true
                                        }
                                    }
                                    Button {
                                        text: layerCard.modelData.slug === "system" ? "Atualizar Sistema + Snapshot" : "Atualizar Camada"
                                        enabled: !updateBridge.busy && !!layerCard.modelData.can_apply_now && ((layerCard.modelData.items || []).length > 0 || layerCard.modelData.slug === "system")
                                        implicitHeight: 32
                                        leftPadding: 14
                                        rightPadding: 14
                                        onClicked: updateBridge.applyLayer(layerCard.modelData.slug)
                                        background: Rectangle {
                                            radius: 8
                                            color: parent.enabled ? (parent.hovered ? "#A855F7" : "#8B5CF6") : "#201736"
                                        }
                                        contentItem: Text {
                                            text: parent.text
                                            color: parent.enabled ? "#FFFFFF" : "#6F5F94"
                                            font.pixelSize: 11
                                            font.bold: true
                                        }
                                    }
                                }
                                Repeater {
                                    model: layerCard.modelData.items || []
                                    delegate: RowLayout {
                                        required property var modelData
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Text { text: "• " + modelData.name; color: "#F5F0FF"; font.pixelSize: 12; font.bold: true }
                                        Text { text: modelData.current_version + " → " + modelData.target_version; color: "#C4B5FD"; font.pixelSize: 11; Layout.fillWidth: true; elide: Text.ElideRight }
                                        Text { text: modelData.source_badge; color: "#9B8AC4"; font.pixelSize: 10; font.bold: true }
                                    }
                                }
                            }
                        }
                    }

                    // Progress bar
                    Rectangle {
                        Layout.fillWidth: true
                        radius: 12
                        color: "#130D21"
                        border.color: "#2A1E47"
                        implicitHeight: pCol.implicitHeight + 20
                        ColumnLayout {
                            id: pCol
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 6
                            Text {
                                Layout.fillWidth: true
                                text: updateBridge.statusMessage
                                color: "#E9D5FF"
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                            }
                            ProgressBar {
                                Layout.fillWidth: true
                                from: 0
                                to: 100
                                value: updateBridge.progress
                            }
                        }
                    }
                }
            }

            // TAB 2: Pontos de Restauração (Snapper Btrfs + grub-btrfs)
            ScrollView {
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    width: parent.width - 36
                    x: 18
                    y: 18
                    spacing: 14

                    Text {
                        text: "Pontos de Restauração Btrfs (Snapper + grub-btrfs)"
                        color: "#F5F0FF"
                        font.pixelSize: 20
                        font.bold: true
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        radius: 12
                        color: "#1B1233"
                        border.color: "#4C3580"
                        implicitHeight: guideTxt.implicitHeight + 20
                        Text {
                            id: guideTxt
                            anchors.fill: parent
                            anchors.margins: 10
                            color: "#DDD6FE"
                            font.pixelSize: 12
                            wrapMode: Text.WordWrap
                            text: "Dica de rollback seguro: para testar um snapshot sem alterar imediatamente a raiz atual, reinicie e selecione \"LottusOS Snapshots (Recuperacao Btrfs)\" no menu GRUB. Se o sistema estiver bom, clique em \"Restaurar\" abaixo para efetivar via `snapper rollback`."
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        TextField {
                            id: snapDescField
                            Layout.fillWidth: true
                            placeholderText: "Descrição do snapshot manual (ex.: Antes de configurar shader/driver)"
                            color: "#F5F0FF"
                            placeholderTextColor: "#7E6DA8"
                            background: Rectangle { radius: 9; color: "#130D21"; border.color: "#3A2866" }
                        }
                        Button {
                            text: "Criar Snapshot Manual"
                            enabled: !updateBridge.busy && !updateBridge.isLiveIso && updateBridge.hasBtrfsSnapper
                            implicitHeight: 36
                            leftPadding: 14
                            rightPadding: 14
                            onClicked: {
                                updateBridge.createSnapshot(snapDescField.text)
                                snapDescField.text = ""
                            }
                            background: Rectangle { radius: 9; color: parent.enabled ? "#8B5CF6" : "#201736" }
                            contentItem: Text { text: parent.text; color: parent.enabled ? "#FFFFFF" : "#6F5F94"; font.pixelSize: 12; font.bold: true }
                        }
                    }

                    Repeater {
                        model: updateBridge.snapshots
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            radius: 12
                            color: "#130D21"
                            border.color: "#2A1E47"
                            implicitHeight: 56
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 14
                                anchors.rightMargin: 14
                                spacing: 12
                                Rectangle {
                                    radius: 7
                                    color: "#2B1B54"
                                    implicitWidth: 46
                                    implicitHeight: 28
                                    Text { anchors.centerIn: parent; text: "#" + modelData.id; color: "#E9D5FF"; font.bold: true; font.pixelSize: 12 }
                                }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2
                                    Text { text: modelData.description || "(sem descrição)"; color: "#F5F0FF"; font.pixelSize: 13; font.bold: true; elide: Text.ElideRight; Layout.fillWidth: true }
                                    Text { text: modelData.date + " • tipo: " + modelData.kind; color: "#A998CF"; font.pixelSize: 11 }
                                }
                                Button {
                                    text: "Restaurar"
                                    enabled: !updateBridge.busy && !updateBridge.isLiveIso
                                    implicitHeight: 30
                                    leftPadding: 12
                                    rightPadding: 12
                                    onClicked: {
                                        win.pendingRollbackId = modelData.id
                                        rollbackDialog.open()
                                    }
                                    background: Rectangle { radius: 8; color: parent.hovered ? "#4C1D95" : "#2B1B54"; border.color: "#8B5CF6" }
                                    contentItem: Text { text: parent.text; color: "#FFFFFF"; font.pixelSize: 11; font.bold: true }
                                }
                            }
                        }
                    }

                    Text {
                        visible: updateBridge.snapshots.length === 0
                        text: updateBridge.isLiveIso
                            ? "Nenhum snapshot listado no Live ISO — snapshots Snapper ficam ativos automaticamente após instalar o LottusOS com Btrfs."
                            : "Nenhum snapshot Btrfs encontrado em /etc/snapper/configs/root."
                        color: "#9B8AC4"
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
            }

            // TAB 3: Saúde & Avançado
            ScrollView {
                clip: true
                contentWidth: availableWidth
                ColumnLayout {
                    width: parent.width - 36
                    x: 18
                    y: 18
                    spacing: 14

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            text: "Saúde do Sistema (Somente Leitura)"
                            color: "#F5F0FF"
                            font.pixelSize: 20
                            font.bold: true
                            Layout.fillWidth: true
                        }
                        Button {
                            text: "Copiar relatório"
                            implicitHeight: 34
                            leftPadding: 14
                            rightPadding: 14
                            onClicked: updateBridge.copyHealthReport()
                            background: Rectangle { radius: 9; color: parent.hovered ? "#A855F7" : "#8B5CF6" }
                            contentItem: Text { text: parent.text; color: "#FFFFFF"; font.pixelSize: 12; font.bold: true }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        radius: 14
                        color: "#130D21"
                        border.color: "#2A1E47"
                        implicitHeight: hCol.implicitHeight + 24
                        ColumnLayout {
                            id: hCol
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 6
                            Text { text: "Kernel: " + (updateBridge.health.kernel || "—"); color: "#F5F0FF"; font.pixelSize: 12 }
                            Text { text: "NVIDIA: " + (updateBridge.health.nvidia_summary || "—"); color: "#D8C8FA"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                            Text { text: "DKMS: " + (updateBridge.health.dkms_status || "—"); color: "#C4B5FD"; font.pixelSize: 11; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                            Text { text: "Áudio: " + (updateBridge.health.pipewire_status || "—") + "  •  Firewall: " + (updateBridge.health.ufw_status || "—"); color: "#D8C8FA"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                            Text { text: "Energia: " + (updateBridge.health.power_summary || "—"); color: "#A7F3D0"; font.pixelSize: 12 }
                            Text { text: "Disco /: " + (updateBridge.health.disk_summary || "—") + "  •  Snapshots: " + (updateBridge.health.snapshot_count || 0); color: "#D8C8FA"; font.pixelSize: 12; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                            Text { text: "cmdline: " + (updateBridge.health.cmdline || "—"); color: "#9B8AC4"; font.pixelSize: 11; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                        }
                    }

                    Text {
                        text: "Recursos Opt-In Avançados (Somente Sistema Instalado + Snapshot Btrfs Automático)"
                        color: "#E9D5FF"
                        font.pixelSize: 15
                        font.bold: true
                        Layout.topMargin: 6
                    }

                    // Opt-in Card 1: lottus-gpu-unlock
                    Rectangle {
                        Layout.fillWidth: true
                        radius: 14
                        color: "#130D21"
                        border.color: "#4A2D6E"
                        implicitHeight: gRow.implicitHeight + 24
                        RowLayout {
                            id: gRow
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 14
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 4
                                Text {
                                    text: "lottus-gpu-unlock (Avançado — padrão 0)"
                                    color: "#F5F0FF"
                                    font.pixelSize: 14
                                    font.bold: true
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: "Alterna `lottus.gpu_unlock=0/1` com snapshot Btrfs automático antes de modificar o GRUB. Estado atual: " + (updateBridge.health.gpu_unlock_enabled ? "Ativado (1)" : "Desativado (padrão 0)") + "."
                                    color: "#B9A8DC"
                                    font.pixelSize: 12
                                    wrapMode: Text.WordWrap
                                }
                            }
                            Button {
                                text: updateBridge.health.gpu_unlock_enabled ? "Restaurar Padrão (0)" : "Ativar (Opt-in)"
                                enabled: !updateBridge.busy && !updateBridge.isLiveIso
                                implicitHeight: 34
                                leftPadding: 14
                                rightPadding: 14
                                onClicked: {
                                    gpuUnlockDialog.targetEnable = !updateBridge.health.gpu_unlock_enabled
                                    gpuUnlockDialog.open()
                                }
                                background: Rectangle { radius: 8; color: parent.enabled ? "#3B226E" : "#1D1433"; border.color: "#8B5CF6" }
                                contentItem: Text { text: parent.text; color: parent.enabled ? "#FFFFFF" : "#6F5F94"; font.pixelSize: 12; font.bold: true }
                            }
                        }
                    }

                    // Opt-in Card 2: x86-64-v3
                    Rectangle {
                        Layout.fillWidth: true
                        radius: 14
                        color: "#130D21"
                        border.color: "#4A2D6E"
                        implicitHeight: vRow.implicitHeight + 24
                        RowLayout {
                            id: vRow
                            anchors.fill: parent
                            anchors.margins: 14
                            spacing: 14
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 4
                                Text {
                                    text: "Otimização de Repositórios x86-64-v3 (Opt-in)"
                                    color: "#F5F0FF"
                                    font.pixelSize: 14
                                    font.bold: true
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: "Valida AVX2 via `lottus-enable-x86-64-v3 --dry-run` antes de habilitar `[cachyos-v3]` com snapshot Btrfs. CPU suportada: " + (updateBridge.health.x86_64_v3_supported ? "Sim (AVX2)" : "Não / N/D") + " • Ativo: " + (updateBridge.health.x86_64_v3_enabled ? "Sim" : "Não") + "."
                                    color: "#B9A8DC"
                                    font.pixelSize: 12
                                    wrapMode: Text.WordWrap
                                }
                            }
                            Button {
                                text: updateBridge.health.x86_64_v3_enabled ? "Já Ativo" : "Habilitar x86-64-v3"
                                enabled: !updateBridge.busy && !updateBridge.isLiveIso && !!updateBridge.health.x86_64_v3_supported && !updateBridge.health.x86_64_v3_enabled
                                implicitHeight: 34
                                leftPadding: 14
                                rightPadding: 14
                                onClicked: v3Dialog.open()
                                background: Rectangle { radius: 8; color: parent.enabled ? "#3B226E" : "#1D1433"; border.color: "#8B5CF6" }
                                contentItem: Text { text: parent.text; color: parent.enabled ? "#FFFFFF" : "#6F5F94"; font.pixelSize: 12; font.bold: true }
                            }
                        }
                    }
                }
            }
        }

        Rectangle {
            visible: win.toastText.length > 0
            Layout.fillWidth: true
            implicitHeight: 34
            color: win.toastError ? "#451526" : "#221640"
            Text {
                anchors.centerIn: parent
                text: win.toastText
                color: win.toastError ? "#FECDD3" : "#E9D5FF"
                font.pixelSize: 12
            }
        }
    }
}
