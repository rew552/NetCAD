# アイコン集と検索用の別名

「汎用」→「アイコンを置く」→[「アイコン集」](media/rough-packs.png)で選びます。最初は「標準」です。分類へ移動するには「種類で探す」（狭い画面では「種類」）を使います。

- **名前から探す**　左上に `AWS S3`、`Azure VNet`、`GCP GKE`、`VMware NSX` などと入力します。選んでいる集にかかわらず、すべてのアイコン集、機器、構成が検索対象です。`アイコン スイッチ` のように「アイコン」を加えると機器と区別できます。
- **役割から探す**　たとえば `オブジェクトストレージ` で、標準の記号と Amazon S3、Blob Storage、Cloud Storage、Object Storage が見つかります。[右の候補の比較](media/rough-object.png)もできます。
- **似た役割を区別する**　`VMware 論理ルーター` で NSX の両階層、`GCP 経路交換` で Cloud Router、`Microsoft デバイス管理` で Intune、`ファイル同期` で OneDrive を探せます。
- **図柄だけ替える**　配置済みのアイコンや機器を選び、右の[「アイコン」](media/rough-picker.png)を開きます。最初は「すべて」です。検索語を残したまま[集を絞れます](media/rough-oci.png)。名前、色、ポートや接続は変わりません。名前は F2 で編集します。
- **集を探す**　左右どちらでも「アイコン集」を開き、`AWS`、`GCP`、`OCI`、`アジュール` などで検索できます。全角の英数字も使えます。狭い画面では Microsoft Azure を選ぶと [Azure](media/rough-azure.png) と表示します。

## 収録内容

標準 136 種に加え、製品・サービス名で選べる 321 項目があります。うち 228 項目がクラウド 4 社のものです。対応する役割には同じ絵を使い、集ごとに枠の形と初期色を変えています。すべて NetCAD 独自の図柄です。公式ロゴや各社の配布素材は含みません。

| アイコン集の見本 | 項目数 | 主な用途 | 定義 |
|---|---:|---|---|
| [標準](media/rough-icons.png) | 136 | 端末、ネットワーク、認証、仮想化、ストレージなど 15 分類 | [標準部品集](../resources/standard.ncadlib) |
| [AWS](media/rough-icons-aws.png) | 75 | VPC、Direct Connect、CloudFront、EC2、EKS、S3、RDS | [AWS](../resources/icons/AWS.ncadlib) |
| [Microsoft Azure](media/rough-icons-azure.png) | 66 | VNet、ExpressRoute、Private Endpoint、AKS、Blob Storage | [Microsoft Azure](../resources/icons/Microsoft_Azure.ncadlib) |
| [Google Cloud](media/rough-icons-gcp.png) | 50 | Cloud Load Balancing、Cloud Run、GKE、BigQuery | [Google Cloud](../resources/icons/Google_Cloud.ncadlib) |
| [Oracle Cloud](media/rough-icons-oci.png) | 37 | VCN、FastConnect、DRG、OCI Compute、Object Storage | [Oracle Cloud](../resources/icons/Oracle_Cloud.ncadlib) |
| [Microsoft](media/rough-icons-ms.png) | 28 | Windows Server、Hyper-V、Entra、Microsoft 365 | [Microsoft](../resources/icons/Microsoft.ncadlib) |
| [VMware](media/rough-icons-vmware.png) | 27 | vSphere、NSX、vSAN、Cloud Foundation | [VMware](../resources/icons/VMware.ncadlib) |
| [Cisco](media/rough-icons-cisco.png) | 21 | Catalyst、Nexus、Meraki、ISE、UCS | [Cisco](../resources/icons/Cisco.ncadlib) |
| [NetApp](media/rough-icons-netapp.png) | 17 | ONTAP、Storage VM、LIF、SnapMirror | [NetApp](../resources/icons/NetApp.ncadlib) |

[標準の白黒見本（24 px）](media/rough-symbols-24.png)・[製品別の白黒見本（24 px）](media/rough-vendors-24.png)

### 図柄の読み方

| 手掛かり | 意味 |
|---|---|
| [双方向の矢印とポート列](media/rough-icons-cisco.png) | スイッチ。積み重ねや上位接続を添えても転送の矢印を残しています。 |
| [円の中の 0・1](media/rough-9.png) | NSX Tier-0 と Tier-1。どちらも論理ルーターです。経路表には行が並ぶ表を使います。 |
| [BGP と向かい合う経路広告](media/rough-icons-gcp.png) | Cloud Router の経路交換。データを中継する位置を示す記号とは区別します。 |
| [文書から配信先へ広がる矢印、L7 と L4](media/rough-icons-aws.png) | コンテンツ配信と負荷分散。負荷分散は上部で処理階層を、下部で分配先を示します。 |
| [L4/7 と L3/4](media/rough-load-balancers.png) | 複数の層に対応する負荷分散サービス。例えば L4/7 は第 4 層と第 7 層に対応します。実際に使うプロトコルは配線や機器の名前に添えます。 |
| [VMK・PG](media/rough-icons-vmware.png) と [LIF](media/rough-icons-netapp.png) | ホストの仮想 NIC、ポートグループ、論理インターフェース。物理カードや IP サブネットと区別します。 |

小さな表示や複数のクラウドが混在する図では、製品名や所属するクラウド名も添えてください。アイコンを選んでも、経路や管理範囲が自動で設定されることはありません。

## 作例を開く

検証用 ZIP の `samples/Rough.ncad` と `samples/Rough.xlsx` には、次の 9 枚の作例と 9 枚のアイコン一覧があります。Excel 形式では名前と絵が一つのグループになり、接続線や絵の各部分も編集できます。

| 標準の作例 | クラウド・仮想化の作例 |
|---|---|
| [社内 LAN と無線認証](media/rough-1.png) | [AWS の Web 配信](media/rough-5.png) |
| [拠点間接続と VPN](media/rough-2.png) | [Azure のハブとスポーク](media/rough-6.png) |
| [Web 公開と名前解決](media/rough-3.png) | [Google Cloud の VPC 接続](media/rough-7.png) |
| [クラウドへのバックアップ](media/rough-4.png) | [Oracle Cloud の閉域接続](media/rough-8.png) |
| [作例の出典・採用理由](diagram-sources.md#クラウドと仮想化のアイコン) | [VMware NSX の階層ルーティング](media/rough-9.png) |

**旧版と共有する場合**　図柄は開いた NetCAD の版に従います。更新前の版では以前の絵で表示され、未収録の図柄は名前が残り、絵はサーバーになります。同じ絵を編集するには今回の NetCAD または XLSX を使ってください。閲覧には PNG・SVG も使えます。

## 部品集で使うとき

下表のキーは[標準部品集](../resources/standard.ncadlib)の図形の `icon` に設定する値です。名前、分類、キーのほか、各キーに `icon-` を付けた語（例 `icon-vpn`）と「アイコン」でも検索できます。表にはそれ以外の別名を載せています。英字の大文字・小文字、全角・半角は区別しません。

製品別では上表の定義ファイルの `icon` を使います。例えば Amazon S3 は `aws:object`、Blob Storage は `azure:object` です。記号は単体で配置されます。機器の内部構造や配線を扱うときは[部品集と構成テンプレート](parts.md)を使います。

既存の図面で名前や配線を保ったまま絵を更新できるよう、保存用のキーは従来のままです。たとえばポートグループは `vmware:subnet` で検索できます。通常の `subnet` 検索ではキーの末尾を別名として扱わず、サブネットを探せます。

### 利用者・拠点

| 名前 | キー | その他の別名 |
|---|---|---|
| 利用者 | `users` | ユーザー、user |
| 端末 | `pc` | パソコン、クライアント、client、computer |
| IP 電話 | `phone` | VoIP、IP電話、IP フォン、IP phone |
| 拠点 | `site` | 本社、支店、支社、営業所、オフィス、branch、office、HQ |
| データセンター | `datacenter` | DC、IDC、data center、data centre、サーバールーム |
| オフィス | `building` | 営業所、ビル、office building |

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
| コアスイッチ | `core` | バックボーン、core switch、コアSW |
| スイッチスタック | `stack` | スタック、stacking、仮想シャーシ |
| エッジルーター | `edge` | 境界ルーター、WAN edge、edge router |
| SD-WAN | `sdwan` | SDWAN、広域ネットワーク、software defined WAN |
| ファブリック | `fabric` | ネットワークファブリック、spine leaf、スパイン、リーフ |
| ネットワークカード | `nic` | 物理NIC、ネットワークアダプター、network interface card、pNIC |
| リーフスイッチ | `leaf` | ToR、データセンタースイッチ、leaf switch、ラック内スイッチ |
| アクセススイッチ | `access` | LANスイッチ、access switch |

### 端末・周辺機器

| 名前 | キー | その他の別名 |
|---|---|---|
| ノートPC | `laptop` | ノートパソコン、ラップトップ、notebook |
| スマートフォン | `mobile` | スマホ、携帯端末、モバイル、smartphone |
| プリンター | `printer` | 複合機、印刷、MFP |
| 監視カメラ | `camera` | IPカメラ、ネットワークカメラ、CCTV |
| IoT センサー | `iot` | モノのインターネット、sensor、センサー、IoT device |

### 回線・クラウド

| 名前 | キー | その他の別名 |
|---|---|---|
| インターネット | `internet` | 公衆網、public internet、公共網 |
| 閉域網 | `private-wan` | 専用線、閉域ネットワーク、IP-VPN、IPVPN、広域イーサネット、MPLS、private WAN、private network |
| VPN ゲートウェイ | `vpn` | VPNゲートウェイ、VPN 装置、仮想専用網、VPN GW、VPNGW、VPN gateway、IPsec、トンネル |
| クラウド | `cloud` | 利用者・拠点、クラウドサービス |
| リージョン | `region` | クラウド、地域、cloud region |
| 可用性ゾーン | `zone` | アベイラビリティゾーン、availability zone、AZ、障害ドメイン、クラウド |
| 専用接続 | `dedicated` | クラウド、専用線、閉域接続、direct connection、leased line、interconnect |
| インターネットGW | `gateway` | インターネットゲートウェイ、internet gateway、IGW、クラウド |
| NAT ゲートウェイ | `nat` | NATGW、NAT gateway、NATゲートウェイ、アドレス変換、クラウド |
| 中継ゲートウェイ | `transit` | ハブ、経路集約、transit gateway、transit hub、クラウド |

### 仮想ネットワーク

| 名前 | キー | その他の別名 |
|---|---|---|
| 仮想ネットワーク | `vnet` | クラウド、VPC、virtual network、virtual private cloud |
| サブネット | `subnet` | ネットワーク分割、ネットワークセグメント、クラウド、segment |
| 公開サブネット | `public` | パブリックサブネット、public subnet、クラウド |
| 非公開サブネット | `private` | プライベートサブネット、private subnet、クラウド |
| ピアリング | `peer` | 相互接続、peering、クラウド |
| ルートテーブル | `route` | ルーティングテーブル、route table、経路表、クラウド |
| プライベート接続 | `endpoint` | エンドポイント、プライベートエンドポイント、private endpoint、private link、閉域接続、クラウド |
| 仮想 NIC | `vnic` | 仮想NIC、仮想アダプター、virtual NIC、network interface、クラウド |
| パブリック IP | `ip` | グローバルIP、固定IP、public IP、公開IP、クラウド |
| プライベートリンク | `link` | サービス接続、プライベート接続、private link、クラウド |

### 公開・配信

| 名前 | キー | その他の別名 |
|---|---|---|
| CDN | `cdn` | コンテンツ配信、キャッシュ配信、content delivery network、クラウド |
| WAF | `waf` | Web ファイアウォール、Webアプリケーションファイアウォール、web application firewall |
| API ゲートウェイ | `api` | APIゲートウェイ、API gateway、API管理、クラウド |
| L7 ロードバランサー | `l7` | アプリケーションゲートウェイ、HTTP、負荷分散、ALB、application load balancer、クラウド |
| L4 ロードバランサー | `l4` | TCP、負荷分散、NLB、network load balancer、クラウド |
| 踏み台 | `bastion` | 踏み台サーバー、堡塁、jump host、bastion host、リモート接続 |
| 広域負荷分散 | `global` | GSLB、グローバル負荷分散、global load balancing、クラウド |
| DDoS 防御 | `ddos` | DoS対策、DDoS protection、クラウド |

### サービス・運用

| 名前 | キー | その他の別名 |
|---|---|---|
| 認証サービス | `auth` | 認証サーバー、authentication、identity、RADIUS、AAA、802.1X、IdP |
| DNS | `dns` | 名前解決、ネームサーバー、DNSサーバー、domain name system、name server |
| プロキシ | `proxy` | プロキシー、リバースプロキシ、プロキシサーバー、reverse proxy、forward proxy |
| 監視 | `monitoring` | 監視サーバー、ネットワーク監視、監視システム、monitor、NMS、SNMP |
| バックアップ | `backup` | 退避、復元、バックアップサーバー、restore、BKP |
| ログ管理 | `logs` | ログ収集、ロギング、logging、syslog、ログ分析 |
| アラート | `alarm` | 警告、通知、alert |
| 監査ログ | `audit` | 操作履歴、証跡、audit trail |
| 分散トレース | `trace` | トレーシング、tracing、APM |
| ダッシュボード | `dashboard` | 分析画面、可視化、メトリクス |
| DHCP | `dhcp` | IPアドレス配布、アドレス配布、dynamic host configuration protocol |

### 認証・セキュリティ

| 名前 | キー | その他の別名 |
|---|---|---|
| アクセス管理 | `iam` | ID管理、認証、権限管理、identity and access management、IAM、RBAC |
| ディレクトリ | `directory` | ID管理、ディレクトリサービス、認証、directory service、LDAP |
| 鍵管理 | `key` | 暗号化キー、暗号鍵、key management、KMS |
| シークレット管理 | `secret` | 秘密情報、秘密管理、secrets、資格情報、vault |
| 証明書 | `cert` | 電子証明書、認証局、certificate、TLS、PKI |
| セキュリティグループ | `sg` | security group、NSG、SG、クラウド |
| アクセス制御リスト | `acl` | ネットワークACL、network ACL、NACL |
| 脅威検知 | `detect` | 侵入検知、検査、IDS、IPS、threat detection |
| ポリシー | `policy` | セキュリティポリシー、ガバナンス、準拠 |
| 多要素認証 | `mfa` | 二要素認証、MFA、2FA、ワンタイムパスワード |
| 境界ファイアウォール | `gateway-fw` | ゲートウェイファイアウォール、境界FW、gateway firewall |

### サーバー・仮想化

| 名前 | キー | その他の別名 |
|---|---|---|
| サーバー | `server` | サーバ、Webサーバー、Web サーバー、Web server、公開サービス、DHCP、アドレス配布 |
| 仮想化ホスト | `hypervisor` | ハイパーバイザー、仮想ホスト、virtualization host |
| 仮想スイッチ | `vswitch` | virtual switch、vSW、仮想SW |
| 仮想マシン | `vm` | virtual machine、仮想サーバー |
| データベース | `database` | DB、データベースサーバー |
| コンピュート | `instance` | 仮想サーバー、インスタンス、計算資源、compute、VM、クラウド |
| 自動スケール | `scale` | 自動拡張、オートスケール、auto scaling、autoscaling、クラウド |
| クラスター | `cluster` | クラスタ、可用性、HA |
| 仮想デスクトップ | `vdi` | virtual desktop、VDI、DaaS |
| 管理サーバー | `manager` | 管理コンソール、management server、管理基盤 |
| 移行 | `migration` | マイグレーション、ライブ移行 |

### コンテナ・アプリ

| 名前 | キー | その他の別名 |
|---|---|---|
| コンテナ | `container` | Docker、クラウド |
| Kubernetes | `k8s` | K8s、コンテナ、オーケストレーション、クラウド |
| Pod | `pod` | ポッド、Kubernetes ワークロード、コンテナ |
| コンテナレジストリ | `registry` | イメージ保管、container registry、artifact registry、クラウド |
| サーバーレス関数 | `function` | 関数、FaaS、serverless function、クラウド |
| Web アプリ | `web` | ウェブサーバー、Webサーバー、Web server、web app、アプリケーション、公開サービス |
| バッチ処理 | `jobs` | ジョブ、スケジュール実行、batch、job |
| コンテナ実行環境 | `runtime` | サーバーレスコンテナ、マネージドコンテナ、container runtime、クラウド |

### ストレージ

| 名前 | キー | その他の別名 |
|---|---|---|
| ストレージ | `storage` | ストレージ装置、ディスクアレイ、disk array |
| ディスクシェルフ | `shelf` | disk shelf、ディスク棚 |
| ボリューム | `volume` | 論理ボリューム |
| LUN | `lun` | logical unit number |
| データストア | `datastore` | data store、DS |
| 共有フォルダー | `share` | 共有フォルダ、file share、共有ディレクトリ |
| オブジェクトストレージ | `object` | バケット、object storage、bucket、クラウド |
| ブロックストレージ | `block` | ディスク、block storage、disk、クラウド |
| ファイルストレージ | `files` | ファイル共有、ファイルサーバー、file storage、NFS、SMB、クラウド |
| アーカイブ | `archive` | 長期保管、コールドストレージ、クラウド |
| スナップショット | `snapshot` | 世代管理、復旧時点 |
| レプリケーション | `replica` | 遠隔複製、レプリカ、replication、DR |
| ストレージ制御装置 | `array` | コントローラー、storage controller、SAN、NAS |

### データベース・分析

| 名前 | キー | その他の別名 |
|---|---|---|
| リレーショナルDB | `sql` | SQL データベース、RDB、relational database、マネージドDB、クラウド |
| NoSQL | `nosql` | ドキュメントDB、キーバリュー、key value、データベース、クラウド |
| キャッシュ | `cache` | インメモリDB、Redis |
| データウェアハウス | `warehouse` | DWH、data warehouse、分析、クラウド |
| データレイク | `lake` | data lake、分析、クラウド |
| 検索エンジン | `search` | インデックス、検索サービス、search engine |
| データ統合 | `etl` | 変換、データ連携、データパイプライン、ETL |
| データ分析 | `analytics` | クエリ、BI |
| AI・機械学習 | `ai` | 人工知能、生成AI、ML、machine learning、AI基盤 |

### 連携・メッセージ

| 名前 | キー | その他の別名 |
|---|---|---|
| メッセージキュー | `queue` | メッセージング、非同期、クラウド |
| 通知サービス | `topic` | パブリッシュ、サブスクライブ、通知、Pub/Sub、pubsub |
| イベントバス | `event` | イベント、イベント駆動、event bus |
| ストリーム処理 | `stream` | データストリーム、streaming、リアルタイム |
| メール | `mail` | メールサーバー、SMTP、メール配信 |
| ワークフロー | `workflow` | オーケストレーション、自動化 |
| チャット | `chat` | コラボレーション、会議、メッセージ |

### 管理・開発

| 名前 | キー | その他の別名 |
|---|---|---|
| アカウント | `account` | 契約、テナント、プロジェクト、subscription |
| リソースグループ | `group` | リソース管理、組織、resource group、organization |
| 構成管理 | `config` | 設定、運用管理 |
| 構成定義 | `iac` | IaC、テンプレート、infrastructure as code |
| コードリポジトリ | `git` | ソース管理、repository |
| CI/CD | `pipeline` | ビルド、デプロイ、パイプライン |

### ラック・電源

| 名前 | キー | その他の別名 |
|---|---|---|
| ラック | `rack` | サーバーラック |
| パッチパネル | `patch` | patch panel、パッチ盤 |
| PDU | `pdu` | 電源分配器、power distribution unit |
| UPS | `ups` | 無停電電源装置、uninterruptible power supply |
| 光ケーブル | `fiber` | 光ファイバー、光回線、optical |
| 電源 | `power` | 電源供給、電源装置、power supply、PSU |
