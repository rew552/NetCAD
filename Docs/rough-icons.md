# 標準アイコンと検索用の別名

「汎用」の左側で「アイコンを置く」を開きます。分類を選ぶには「種類で探す」を使います。たとえば `WLC` で無線コントローラー、`RADIUS` で認証サービス、`MPLS` で閉域網が見つかります。機器と同じ名前で探すときは `アイコン スイッチ` のように入力します。

![利用者・拠点からラック・電源まで、標準アイコン全36種](media/rough-icons.png)

スイッチはポート列、仮想スイッチは V、認証サービスは盾で見分けます。[白黒の小さい見本（24 px）](media/rough-symbols-24.png)も同じ並びです。機器の見出しには右の[アイコン選択欄](media/rough-picker.png)から指定できます。絵だけを変更でき、部品やポートは増えません。

## 作例を開く

配布 ZIP の `samples/Rough.ncad` と `samples/Rough.xlsx` は同じ 5 シート構成です。[無線認証](media/rough-1.png)、[拠点間接続](media/rough-2.png)、[Web 公開](media/rough-3.png)、[バックアップ](media/rough-4.png)の次に一覧が入っています。[採用理由と出典](diagram-sources.md#標準アイコンで描く4つの構成)に変更前の図もあります。

**旧版と図を共有する場合**　この版で加えた 11 種を旧版で開くと、名前はそのままで絵がサーバーになります。相手が同じ絵を編集するには今回の NetCAD または XLSX を、閲覧するには PNG・SVG を使います。

## 部品集で使うとき

下表のキーは [標準部品集](../resources/standard.ncadlib)の図形の `icon` に設定する値です。名前、分類、キーのほか、各キーに `icon-` を付けた語（例 `icon-vpn`）と「アイコン」でも検索できます。表の別名欄にはそれ以外の語を載せています。英字は全角・半角、大文字・小文字のどちらでも検索できます。検索用の語は名称や機能の定義には影響しません。

### 利用者・拠点

| 名前 | キー | その他の別名 |
|---|---|---|
| 利用者 | `users` | ユーザー、user |
| 端末 | `pc` | パソコン、クライアント、client、computer |
| IP 電話 | `phone` | VoIP、IP電話、IP フォン、IP phone |
| 拠点 | `site` | 本社、支店、支社、営業所、オフィス、branch、office、HQ |
| データセンター | `datacenter` | DC、IDC、data center、data centre、サーバールーム |

### ネットワーク

| 名前 | キー | その他の別名 |
|---|---|---|
| スイッチ | `switch` | SW、スイッチングハブ、L2SW、L3SW |
| ルーター | `router` | ルータ、RT |
| ファイアウォール | `firewall` | FW、ファイアーウォール、ファイアウォール装置、ファイヤーウォール |
| 負荷分散 | `lb` | ロードバランサー、load balancer、負荷分散装置 |
| 無線 AP | `ap` | 無線AP、アクセスポイント、access point、Wi-Fi、WiFi |
| 無線コントローラー | `wlc` | 無線 LAN コントローラー、無線LANコントローラー、無線制御、無線LAN制御、無線APコントローラー、wireless LAN controller、WLAN controller、Wi-Fi controller |
| 回線終端装置 | `onu` | 光回線、FTTH、光回線終端装置、optical network unit |

### 回線・クラウド

| 名前 | キー | その他の別名 |
|---|---|---|
| インターネット | `internet` | 公衆網、public internet、公共網 |
| 閉域網 | `private-wan` | 専用線、閉域ネットワーク、IP-VPN、IPVPN、広域イーサネット、MPLS、private WAN、private network |
| VPN ゲートウェイ | `vpn` | VPNゲートウェイ、VPN 装置、仮想専用網、VPN GW、VPNGW、VPN gateway、IPsec、トンネル |
| クラウド | `cloud` | 利用者・拠点、クラウドサービス |

### サービス・運用

| 名前 | キー | その他の別名 |
|---|---|---|
| 認証サービス | `auth` | 認証サーバー、authentication、identity、RADIUS、AAA、802.1X、IdP |
| DNS | `dns` | 名前解決、ネームサーバー、DNSサーバー、domain name system、name server |
| プロキシ | `proxy` | プロキシー、リバースプロキシ、プロキシサーバー、reverse proxy、forward proxy |
| 監視 | `monitoring` | 監視サーバー、ネットワーク監視、監視システム、monitor、NMS、SNMP |
| バックアップ | `backup` | 退避、復元、バックアップサーバー、restore、BKP |

### サーバー・仮想化

| 名前 | キー | その他の別名 |
|---|---|---|
| サーバー | `server` | サーバ、Webサーバー、Web サーバー、Web server、公開サービス、DHCP、アドレス配布 |
| 仮想化ホスト | `hypervisor` | ハイパーバイザー、仮想ホスト、virtualization host |
| 仮想スイッチ | `vswitch` | virtual switch、vSW、仮想SW |
| 仮想マシン | `vm` | virtual machine、仮想サーバー |
| データベース | `database` | DB、データベースサーバー |

### ストレージ

| 名前 | キー | その他の別名 |
|---|---|---|
| ストレージ | `storage` | ストレージ装置、ディスクアレイ、disk array |
| ディスクシェルフ | `shelf` | disk shelf、ディスク棚 |
| ボリューム | `volume` | 論理ボリューム |
| LUN | `lun` | logical unit number |
| データストア | `datastore` | data store、DS |
| 共有フォルダー | `share` | 共有フォルダ、file share、共有ディレクトリ |

### ラック・電源

| 名前 | キー | その他の別名 |
|---|---|---|
| ラック | `rack` | サーバーラック |
| パッチパネル | `patch` | patch panel、パッチ盤 |
| PDU | `pdu` | 電源分配器、power distribution unit |
| UPS | `ups` | 無停電電源装置、uninterruptible power supply |
