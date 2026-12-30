/* LottusOS 1.0 Obsidian — Calamares Slideshow (PT-BR, Purple Obsidian) */
import QtQuick
import calamares.slideshow 1.0

Presentation {
    id: presentation

    function nextSlide() {
        presentation.goToNextSlide()
    }

    Timer {
        id: advanceTimer
        interval: 9000
        running: presentation.activatedInCalamares
        repeat: true
        onTriggered: nextSlide()
    }

    component LottusSlide: Slide {
        property string badge: ""
        property string headline: ""
        property string body: ""

        Rectangle {
            anchors.fill: parent
            gradient: Gradient {
                GradientStop { position: 0.0; color: "#0B0714" }
                GradientStop { position: 0.55; color: "#150D29" }
                GradientStop { position: 1.0; color: "#1F123B" }
            }

            Rectangle {
                anchors.centerIn: parent
                width: Math.min(parent.width - 72, 680)
                height: col.implicitHeight + 56
                radius: 20
                color: "#130D21"
                border.color: "#3A2666"
                border.width: 1

                Column {
                    id: col
                    anchors.centerIn: parent
                    width: parent.width - 56
                    spacing: 16

                    Image {
                        source: "logo.png"
                        width: 68
                        height: 68
                        fillMode: Image.PreserveAspectFit
                        anchors.horizontalCenter: parent.horizontalCenter
                    }

                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        radius: 10
                        color: "#2B1B54"
                        border.color: "#8B5CF6"
                        width: badgeText.implicitWidth + 24
                        height: 28
                        Text {
                            id: badgeText
                            anchors.centerIn: parent
                            text: badge
                            color: "#E9D5FF"
                            font.family: "SF Pro Rounded"
                            font.pixelSize: 12
                            font.bold: true
                        }
                    }

                    Text {
                        width: parent.width
                        text: headline
                        color: "#F5F0FF"
                        font.family: "SF Pro Rounded"
                        font.pixelSize: 22
                        font.bold: true
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                    }

                    Text {
                        width: parent.width
                        text: body
                        color: "#C4B5FD"
                        font.family: "SF Pro Rounded"
                        font.pixelSize: 14
                        lineHeight: 1.35
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }
    }

    LottusSlide {
        badge: "DUAL KERNEL • ARCH + CACHYOS"
        headline: "Fluidez Gaming com Rede de Segurança LTS"
        body: "O LottusOS 1.0 Obsidian instala linux-cachyos como padrão de alto desempenho e linux-lts como kernel de recuperação, ambos com driver NVIDIA Wayland DKMS pronto no boot."
    }

    LottusSlide {
        badge: "GAMING PRONTO & DESEMPENHO MÁXIMO"
        headline: "Steam, Proton-CachyOS, HDR e Plano Performance"
        body: "Seu sistema já nasce configurado em Máximo Desempenho respeitando o Turbo Boost da BIOS, com cachyos-gaming-meta, PipeWire de baixa latência, MangoHud, Gamescope e 4K HDR nativo no Plasma 6."
    }

    LottusSlide {
        badge: "LOTTUS STORE UNIFICADA"
        headline: "Milhares de Apps, Proton-GE e Atualizações em Um Só Lugar"
        body: "Navegue pelo catálogo completo do Flathub, pacotes nativos Arch/CachyOS com ícones e avaliações reais ODRS, além da aba Gaming & Proton com verificação SHA-512."
    }

    LottusSlide {
        badge: "INSTALAÇÃO ENXUTA SOB ESCOLHA"
        headline: "Você Decide o Que Entra no Primeiro Boot"
        body: "Ao reiniciar, o Lottus Welcome permite escolher seu fuso horário, players de vídeo e música preferidos, extras gamer e ferramentas de Dev & IA — mantendo o sistema leve e limpo."
    }

    LottusSlide {
        badge: "ROLLBACK BTRFS + SNAPPER + GRUB-BTRFS"
        headline: "Snapshots Automáticos e Recuperação Direto no Boot"
        body: "Seus subvolumes @, @home, @snapshots, @log e @pkg com compressão zstd permitem criar pontos de restauração antes de atualizar e voltar no tempo pelo próprio menu GRUB."
    }

    function onActivate() {
        presentation.currentSlide = 0
    }

    function onLeave() {
    }
}
