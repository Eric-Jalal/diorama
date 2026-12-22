# What each provider's things are for

2026-12-22. [roles.md](roles.md) gave a shape to each thing a resource can be for. This is
the list that says, for the kinds of thing Kubernetes, Argo CD, AWS and Google Cloud have,
which of those each one is.

**Since 2026-12-22, later the same day, seventeen of the shapes are drawn as tokens
([tokens.md](tokens.md)); the frames in this document show the first drawing. The lists and
the decisions hold.**

![The legend of AWS: every kind listed, standing with its family](../shots/39-legend-aws.png)
![One family from near: each thing says what its maker calls it and what it is](../shots/43-legend-aws-keeps.png)

```
diorama --legend aws            # or kubernetes, argo, gcp
```

A source names a thing as its provider's records name it and says nothing of how it is
drawn:

```
{"op":"put","key":"acct/uploads","kind":"AWS::S3::Bucket","name":"uploads","status":"ok"}
{"op":"put","key":"proj/orders","kind":"pubsub.googleapis.com/Topic","name":"orders","status":"ok"}
{"op":"put","key":"k8s/demo/ns/shop/cm/settings","kind":"k8s/configmap","name":"settings"}
```

The first is a pail with `S3 BUCKET uploads` over it, the second a mast, the third a sheet
of writing.

## What a thing can be for

**Since 2026-12-22 (later the same day) seventeen of these are drawn as tokens, not as the
things they were first drawn as ([tokens.md](tokens.md)); the Why column says how each is drawn
now.**

| Is | Answers | Drawn as | Why |
| an estate | where things are | `hall` | the ground all that one owner has stands on |
| a region | where things are | `isle` | one part of the world, apart from the others |
| a network | where things are | `dome` | a network one must be let into, with all that is in it under one shell |
| a subnet | where things are | `plot` | a walled part of a network |
| a cluster | where things are | `hall` | a floor on which workloads stand |
| a group by purpose | where things are | `isle` | an island of things that belong together |
| a machine | what runs | `server` | a plain case: one machine that stands alone |
| a machine others run on | what runs | `rack` | a cabinet: a machine that carries what others own |
| a group of the same | what runs | `station` | a rack of things that are alike, one unit for each |
| one of a group | what runs | `unit` | a unit of a rack |
| a container | what runs | `crate` | a shipping container |
| a function | what runs | `bolt` | a token with a bolt of lightning: it runs only when it is called |
| a schedule | what runs | `clock` | a token with a clock face: it happens by the hour |
| a balancer | what connects | `hub` | a hub: one address for many behind it |
| a way in or out | what connects | `gate` | a gate through the edge of a network |
| a name | what connects | `globe` | a globe: a name the world can look up |
| an edge | what connects | `dish` | a token with a middle and four places round it: handed out near those who ask |
| rules of passage | what connects | `shield` | a token with a shield: what traffic may pass |
| a database | what keeps | `drum` | three discs: records that are asked for one by one |
| a cache | what keeps | `chip` | a round token with a chip: what is kept in memory |
| a store of objects | what keeps | `bucket` | a round token with a folder: things are put in whole |
| a volume | what keeps | `disk` | a round token with a platter: a drive that something mounts |
| a warehouse | what keeps | `silo` | a round token with rising bars: a great store that is asked questions |
| a registry | what keeps | `shelf` | a round token with four boxes: what was built, or what it is built from |
| a queue | what passes on | `belt` | a token with three in a line: each waits its turn and is taken once |
| a topic | what passes on | `mast` | a token with one place telling three: told once, heard by all who listen |
| a pipeline | what passes on | `belt` | a token with three in a line: work moves from step to step |
| a secret | who and what may | `lock` | a token with a padlock: what must not be read by all |
| settings | who and what may | `sheet` | a token with three sliders: settings that others read |
| an identity | who and what may | `badge` | a token with a card and a face: who a program is, or proof of it |
| a person | who and what may | `pawn` | a token with a head and shoulders: someone, or a group of people |
| a permission | who and what may | `shield` | a token with a shield: what an identity may do |
| a scaler | what steers | `dial` | a token with a gauge: it adds and takes away as it reads |
| a watch | what steers | `dial` | a token with a gauge: it warns, or holds to a limit |
| a plan | what steers | `plan` | a token with a branch: how things are meant to be |

## What is listed

Written is what stands on the thing, in capitals as it is drawn.
### Kubernetes


| Recorded as | Written | Is | Drawn as |
|---|---|---|---|
| `k8s/cluster` | CLUSTER | a cluster | `hall` |
| `k8s/namespace` | NAMESPACE | a group by purpose | `isle` |
| `k8s/node` | NODE | a machine others run on | `rack` |
| `k8s/deployment.apps` | DEPLOYMENT | a group of the same | `station` |
| `k8s/statefulset.apps` | STATEFULSET | a group of the same | `station` |
| `k8s/daemonset.apps` | DAEMONSET | a group of the same | `station` |
| `k8s/replicaset.apps` | REPLICASET | a group of the same | `station` |
| `k8s/job.batch` | JOB | a group of the same | `station` |
| `k8s/pod` | POD | one of a group | `unit` |
| `k8s/container` | CONTAINER | a container | `crate` |
| `k8s/cronjob.batch` | CRONJOB | a schedule | `clock` |
| `k8s/service` | SERVICE | a balancer | `hub` |
| `k8s/ingress.networking.k8s.io` | INGRESS | a way in or out | `gate` |
| `k8s/gateway.gateway.networking.k8s.io` | GATEWAY | a way in or out | `gate` |
| `k8s/networkpolicy.networking.k8s.io` | NETWORK POLICY | rules of passage | `shield` |
| `k8s/poddisruptionbudget.policy` | DISRUPTION BUDGET | rules of passage | `shield` |
| `k8s/persistentvolumeclaim` | PVC | a volume | `disk` |
| `k8s/persistentvolume` | PV | a volume | `disk` |
| `k8s/secret` | SECRET | a secret | `lock` |
| `k8s/configmap` | CONFIGMAP | settings | `sheet` |
| `k8s/storageclass.storage.k8s.io` | STORAGE CLASS | settings | `sheet` |
| `k8s/customresourcedefinition.apiextensions.k8s.io` | CRD | settings | `sheet` |
| `k8s/serviceaccount` | SERVICE ACCOUNT | an identity | `badge` |
| `k8s/role.rbac.authorization.k8s.io` | ROLE | a permission | `shield` |
| `k8s/clusterrole.rbac.authorization.k8s.io` | CLUSTER ROLE | a permission | `shield` |
| `k8s/rolebinding.rbac.authorization.k8s.io` | ROLE BINDING | a permission | `shield` |
| `k8s/clusterrolebinding.rbac.authorization.k8s.io` | CLUSTER ROLE BINDING | a permission | `shield` |
| `k8s/horizontalpodautoscaler.autoscaling` | HPA | a scaler | `dial` |
| `k8s/resourcequota` | QUOTA | a watch | `dial` |
| `k8s/limitrange` | LIMIT RANGE | a watch | `dial` |
| `k8s/certificate.cert-manager.io` | CERTIFICATE | an identity | `badge` |
| `k8s/issuer.cert-manager.io` | ISSUER | an identity | `badge` |
| `k8s/clusterissuer.cert-manager.io` | CLUSTER ISSUER | an identity | `badge` |
| `k8s/externalsecret.external-secrets.io` | EXTERNAL SECRET | a secret | `lock` |
| `k8s/servicemonitor.monitoring.coreos.com` | SERVICE MONITOR | a watch | `dial` |
| `k8s/prometheusrule.monitoring.coreos.com` | PROMETHEUS RULE | a watch | `dial` |
| `k8s/scaledobject.keda.sh` | SCALED OBJECT | a scaler | `dial` |
| `k8s/kustomization.kustomize.toolkit.fluxcd.io` | KUSTOMIZATION | a plan | `plan` |
| `k8s/helmrelease.helm.toolkit.fluxcd.io` | HELM RELEASE | a plan | `plan` |
| `k8s/gitrepository.source.toolkit.fluxcd.io` | GIT REPOSITORY | a registry | `shelf` |


### Argo CD


| Recorded as | Written | Is | Drawn as |
|---|---|---|---|
| `k8s/application.argoproj.io` | APPLICATION | a plan | `plan` |
| `k8s/applicationset.argoproj.io` | APPLICATION SET | a plan | `plan` |
| `k8s/appproject.argoproj.io` | PROJECT | a group by purpose | `isle` |
| `k8s/rollout.argoproj.io` | ROLLOUT | a group of the same | `station` |
| `k8s/workflow.argoproj.io` | WORKFLOW | a pipeline | `belt` |
| `k8s/cronworkflow.argoproj.io` | CRON WORKFLOW | a schedule | `clock` |
| `k8s/workflowtemplate.argoproj.io` | WORKFLOW TEMPLATE | settings | `sheet` |
| `argocd/repository` | REPOSITORY | a registry | `shelf` |
| `argocd/cluster` | DESTINATION | a cluster | `hall` |


### AWS


| Recorded as | Written | Is | Drawn as |
|---|---|---|---|
| `AWS::Organizations::Organization` | ORGANIZATION | an estate | `hall` |
| `AWS::Organizations::Account` | ACCOUNT | an estate | `hall` |
| `AWS::Region` | REGION | a region | `isle` |
| `AWS::EC2::VPC` | VPC | a network | `dome` |
| `AWS::EC2::Subnet` | SUBNET | a subnet | `plot` |
| `AWS::EKS::Cluster` | EKS CLUSTER | a cluster | `hall` |
| `AWS::ECS::Cluster` | ECS CLUSTER | a cluster | `hall` |
| `AWS::ResourceGroups::Group` | RESOURCE GROUP | a group by purpose | `isle` |
| `AWS::EC2::Instance` | EC2 INSTANCE | a machine | `server` |
| `AWS::AutoScaling::AutoScalingGroup` | AUTO SCALING GROUP | a group of the same | `station` |
| `AWS::EKS::Nodegroup` | NODE GROUP | a group of the same | `station` |
| `AWS::ECS::Service` | ECS SERVICE | a group of the same | `station` |
| `AWS::AppRunner::Service` | APP RUNNER | a group of the same | `station` |
| `AWS::ECS::Task` | ECS TASK | one of a group | `unit` |
| `AWS::AutoScaling::Instance` | INSTANCE | one of a group | `unit` |
| `AWS::Lambda::Function` | LAMBDA | a function | `bolt` |
| `AWS::Scheduler::Schedule` | SCHEDULE | a schedule | `clock` |
| `AWS::Events::Rule` | EVENTS RULE | a schedule | `clock` |
| `AWS::ElasticLoadBalancingV2::LoadBalancer` | LOAD BALANCER | a balancer | `hub` |
| `AWS::ElasticLoadBalancingV2::TargetGroup` | TARGET GROUP | a balancer | `hub` |
| `AWS::EC2::InternetGateway` | INTERNET GATEWAY | a way in or out | `gate` |
| `AWS::EC2::NatGateway` | NAT GATEWAY | a way in or out | `gate` |
| `AWS::EC2::VPNGateway` | VPN GATEWAY | a way in or out | `gate` |
| `AWS::EC2::TransitGateway` | TRANSIT GATEWAY | a way in or out | `gate` |
| `AWS::EC2::VPCPeeringConnection` | PEERING | a way in or out | `gate` |
| `AWS::EC2::VPCEndpoint` | VPC ENDPOINT | a way in or out | `gate` |
| `AWS::ApiGateway::RestApi` | API GATEWAY | a way in or out | `gate` |
| `AWS::ApiGatewayV2::Api` | HTTP API | a way in or out | `gate` |
| `AWS::Route53::HostedZone` | HOSTED ZONE | a name | `globe` |
| `AWS::Route53::RecordSet` | DNS RECORD | a name | `globe` |
| `AWS::CloudFront::Distribution` | CLOUDFRONT | an edge | `dish` |
| `AWS::EC2::SecurityGroup` | SECURITY GROUP | rules of passage | `shield` |
| `AWS::EC2::NetworkAcl` | NETWORK ACL | rules of passage | `shield` |
| `AWS::WAFv2::WebACL` | WEB ACL | rules of passage | `shield` |
| `AWS::RDS::DBInstance` | RDS INSTANCE | a database | `drum` |
| `AWS::RDS::DBCluster` | RDS CLUSTER | a database | `drum` |
| `AWS::DynamoDB::Table` | DYNAMODB TABLE | a database | `drum` |
| `AWS::ElastiCache::CacheCluster` | ELASTICACHE | a cache | `chip` |
| `AWS::ElastiCache::ReplicationGroup` | REPLICATION GROUP | a cache | `chip` |
| `AWS::MemoryDB::Cluster` | MEMORYDB | a cache | `chip` |
| `AWS::S3::Bucket` | S3 BUCKET | a store of objects | `bucket` |
| `AWS::EC2::Volume` | EBS VOLUME | a volume | `disk` |
| `AWS::EFS::FileSystem` | EFS | a volume | `disk` |
| `AWS::Redshift::Cluster` | REDSHIFT | a warehouse | `silo` |
| `AWS::OpenSearchService::Domain` | OPENSEARCH | a warehouse | `silo` |
| `AWS::Athena::WorkGroup` | ATHENA | a warehouse | `silo` |
| `AWS::Logs::LogGroup` | LOG GROUP | a warehouse | `silo` |
| `AWS::ECR::Repository` | ECR REPOSITORY | a registry | `shelf` |
| `AWS::CodeCommit::Repository` | CODECOMMIT | a registry | `shelf` |
| `AWS::SQS::Queue` | SQS QUEUE | a queue | `belt` |
| `AWS::SNS::Topic` | SNS TOPIC | a topic | `mast` |
| `AWS::Kinesis::Stream` | KINESIS STREAM | a topic | `mast` |
| `AWS::Events::EventBus` | EVENT BUS | a topic | `mast` |
| `AWS::MSK::Cluster` | MSK | a topic | `mast` |
| `AWS::StepFunctions::StateMachine` | STATE MACHINE | a pipeline | `belt` |
| `AWS::CodePipeline::Pipeline` | CODEPIPELINE | a pipeline | `belt` |
| `AWS::CodeBuild::Project` | CODEBUILD | a pipeline | `belt` |
| `AWS::SecretsManager::Secret` | SECRET | a secret | `lock` |
| `AWS::KMS::Key` | KMS KEY | a secret | `lock` |
| `AWS::SSM::Parameter` | PARAMETER | settings | `sheet` |
| `AWS::AppConfig::Application` | APPCONFIG | settings | `sheet` |
| `AWS::IAM::Role` | IAM ROLE | an identity | `badge` |
| `AWS::IAM::InstanceProfile` | INSTANCE PROFILE | an identity | `badge` |
| `AWS::CertificateManager::Certificate` | CERTIFICATE | an identity | `badge` |
| `AWS::IAM::User` | IAM USER | a person | `pawn` |
| `AWS::IAM::Group` | IAM GROUP | a person | `pawn` |
| `AWS::IAM::ManagedPolicy` | IAM POLICY | a permission | `shield` |
| `AWS::AutoScaling::ScalingPolicy` | SCALING POLICY | a scaler | `dial` |
| `AWS::ApplicationAutoScaling::ScalableTarget` | SCALABLE TARGET | a scaler | `dial` |
| `AWS::CloudWatch::Alarm` | ALARM | a watch | `dial` |
| `AWS::CloudFormation::Stack` | STACK | a plan | `plan` |


### Google Cloud


| Recorded as | Written | Is | Drawn as |
|---|---|---|---|
| `cloudresourcemanager.googleapis.com/Organization` | ORGANIZATION | an estate | `hall` |
| `cloudresourcemanager.googleapis.com/Folder` | FOLDER | an estate | `hall` |
| `cloudresourcemanager.googleapis.com/Project` | PROJECT | an estate | `hall` |
| `compute.googleapis.com/Region` | REGION | a region | `isle` |
| `compute.googleapis.com/Network` | VPC NETWORK | a network | `dome` |
| `compute.googleapis.com/Subnetwork` | SUBNET | a subnet | `plot` |
| `container.googleapis.com/Cluster` | GKE CLUSTER | a cluster | `hall` |
| `compute.googleapis.com/Instance` | VM INSTANCE | a machine | `server` |
| `compute.googleapis.com/InstanceGroupManager` | INSTANCE GROUP | a group of the same | `station` |
| `container.googleapis.com/NodePool` | NODE POOL | a group of the same | `station` |
| `run.googleapis.com/Service` | CLOUD RUN | a group of the same | `station` |
| `run.googleapis.com/Job` | CLOUD RUN JOB | a group of the same | `station` |
| `appengine.googleapis.com/Service` | APP ENGINE | a group of the same | `station` |
| `compute.googleapis.com/ManagedInstance` | INSTANCE | one of a group | `unit` |
| `run.googleapis.com/Revision` | REVISION | one of a group | `unit` |
| `cloudfunctions.googleapis.com/Function` | CLOUD FUNCTION | a function | `bolt` |
| `cloudscheduler.googleapis.com/Job` | SCHEDULER JOB | a schedule | `clock` |
| `compute.googleapis.com/ForwardingRule` | LOAD BALANCER | a balancer | `hub` |
| `compute.googleapis.com/BackendService` | BACKEND SERVICE | a balancer | `hub` |
| `compute.googleapis.com/Router` | CLOUD ROUTER | a way in or out | `gate` |
| `compute.googleapis.com/VpnGateway` | VPN GATEWAY | a way in or out | `gate` |
| `compute.googleapis.com/VpnTunnel` | VPN TUNNEL | a way in or out | `gate` |
| `compute.googleapis.com/InterconnectAttachment` | INTERCONNECT | a way in or out | `gate` |
| `apigateway.googleapis.com/Gateway` | API GATEWAY | a way in or out | `gate` |
| `vpcaccess.googleapis.com/Connector` | VPC CONNECTOR | a way in or out | `gate` |
| `dns.googleapis.com/ManagedZone` | DNS ZONE | a name | `globe` |
| `compute.googleapis.com/Firewall` | FIREWALL RULE | rules of passage | `shield` |
| `compute.googleapis.com/SecurityPolicy` | CLOUD ARMOR | rules of passage | `shield` |
| `sqladmin.googleapis.com/Instance` | CLOUD SQL | a database | `drum` |
| `spanner.googleapis.com/Instance` | SPANNER | a database | `drum` |
| `firestore.googleapis.com/Database` | FIRESTORE | a database | `drum` |
| `bigtableadmin.googleapis.com/Instance` | BIGTABLE | a database | `drum` |
| `redis.googleapis.com/Instance` | MEMORYSTORE | a cache | `chip` |
| `storage.googleapis.com/Bucket` | GCS BUCKET | a store of objects | `bucket` |
| `compute.googleapis.com/Disk` | DISK | a volume | `disk` |
| `file.googleapis.com/Instance` | FILESTORE | a volume | `disk` |
| `bigquery.googleapis.com/Dataset` | BIGQUERY DATASET | a warehouse | `silo` |
| `logging.googleapis.com/LogBucket` | LOG BUCKET | a warehouse | `silo` |
| `artifactregistry.googleapis.com/Repository` | ARTIFACT REGISTRY | a registry | `shelf` |
| `pubsub.googleapis.com/Topic` | PUB/SUB TOPIC | a topic | `mast` |
| `pubsub.googleapis.com/Subscription` | SUBSCRIPTION | a queue | `belt` |
| `cloudtasks.googleapis.com/Queue` | TASKS QUEUE | a queue | `belt` |
| `workflows.googleapis.com/Workflow` | WORKFLOW | a pipeline | `belt` |
| `secretmanager.googleapis.com/Secret` | SECRET | a secret | `lock` |
| `cloudkms.googleapis.com/CryptoKey` | KMS KEY | a secret | `lock` |
| `iam.googleapis.com/ServiceAccount` | SERVICE ACCOUNT | an identity | `badge` |
| `certificatemanager.googleapis.com/Certificate` | CERTIFICATE | an identity | `badge` |
| `iam.googleapis.com/Role` | IAM ROLE | a permission | `shield` |
| `compute.googleapis.com/Autoscaler` | AUTOSCALER | a scaler | `dial` |
| `monitoring.googleapis.com/AlertPolicy` | ALERT POLICY | a watch | `dial` |

![Kubernetes](../shots/41-legend-kubernetes.png)
![Argo CD](../shots/42-legend-argo.png)
![Google Cloud](../shots/40-legend-gcp.png)

## Two estates as examples

![An AWS account: a region, a network with two subnets, and what stands outside it](../shots/44-estate-aws.png)
![The private subnet from near: two racks, a database anyone can reach, its security group, a cache](../shots/46-estate-aws-private.png)
![A Google Cloud project: a network across two regions](../shots/45-estate-gcp.png)

```
diorama --file examples/aws/estate.jsonl
diorama --file examples/gcp/estate.jsonl
```

Both are made up. Each says what there is, a parent for each thing and the links between
them, and no shape, size or colour: [`examples/aws/estate.jsonl`](https://github.com/Eric-Jalal/diorama/blob/5a8ea0fea7e10be352bae6259a3cfdf2fdd503a1/examples/aws/estate.jsonl),
[`examples/gcp/estate.jsonl`](https://github.com/Eric-Jalal/diorama/blob/5a8ea0fea7e10be352bae6259a3cfdf2fdd503a1/examples/gcp/estate.jsonl). They define only what the
catalogue does not have: the internet, people, and how each kind of link is drawn.

## Decisions

**D71, 2026-12-22. A kind is named as its provider's own records name it.**
([`ENTRIES`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/catalog/src/entries.rs#L20)) For AWS that is the resource type of
CloudFormation (`AWS::S3::Bucket`), which its inventory and configuration services use too.
For Google Cloud it is the asset type of Cloud Asset Inventory
(`storage.googleapis.com/Bucket`). For Kubernetes it is `k8s/` and the kind in lower case with
its group after a dot, as `kubectl get` takes it (`k8s/deployment.apps`); Argo CD's kinds are
custom resources of a cluster and are named the same way (`k8s/application.argoproj.io`).
So whatever reads a provider can pass the name on unchanged, and no reader needs a table of
its own. Where a provider has no such name for a thing (a region, a task of a service, a
container, a repository Argo CD reads) the entry is named in the same manner; the list marks
each of these.

**D72, 2026-12-22. A kind may carry a label: what is written on its things.**
([`label`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/model/src/kind.rs#L293), [`title`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/model/src/world.rs#L57)) Nobody
wants `AWS::ELASTICLOADBALANCINGV2::LOADBALANCER` on a hub. A kind now has an optional label,
the word people say (`load balancer`); it is what stands on the thing, in the panel of
details and in the list of search, and search finds a thing by it. A kind without one is
written by its name, as before, so nothing that exists changes.

**D73, 2026-12-22. What a thing is for decides its shape, its size and its colour.**
([`Is`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/catalog/src/lib.rs#L81), [`role`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/catalog/src/lib.rs#L180), [`Entry::kind`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/catalog/src/lib.rs#L430)) Thirty-five purposes in seven
families, the table above. An entry of the list is a name, a label and a purpose; its kind is
made from the purpose. A place is ground that packs what stands on it and opens as one comes
near; a group is a rack of its members; the rest are things. So two providers' buckets cannot
drift apart in look, and adding a product is one line.

**D74, 2026-12-22. Where two purposes share a shape, colour tells them apart.** Thirty shapes
serve thirty-five purposes. A queue and a pipeline are both a belt (work that waits its turn,
work that moves from step to step); a scaler and a watch both a dial; rules of passage and a
permission both a shield; an estate and a cluster both a floor; a region and a group by
purpose both an island. Each pair differs in colour, and a test holds that it does. More
shapes were possible; these pairs are near enough in meaning that one outline for both is
right, and the word on the thing says the rest.

**D75, 2026-12-22. Every world knows the catalogue.**
([`App::new`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/app/src/app.rs#L42), [`kinds`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/catalog/src/lib.rs#L449)) Its kinds are defined before any
source speaks. A source may still define a kind of its own, or redefine one of these: a kind
is data, and the last word holds.

**D76, 2026-12-22. A legend for each provider.**
([`legend`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/catalog/src/lib.rs#L459), [`--legend`](https://github.com/Eric-Jalal/diorama/blob/d178c99532567538e0cdcba6770acc7b1de94aa1/crates/app/src/main.rs#L192)) `--legend PROVIDER` is a
world with one thing of every listed kind, standing on an island with the others of its
family and named by what it is for, so that the word on it and its meaning are read
together. Choosing one shows the name it is recorded under and why it is drawn so.

**D77, 2026-12-22. Where a thing stands says what network it is in.** A thing's parent is the
smallest place that holds it. On AWS that is the subnet for what has an address in one (an
instance, a task, a database), the network for what is attached to the network itself (an
internet gateway), the region for what is regional and reached through the provider's own
network (a queue, a function outside the network, a bucket), and the account for what is
global (a hosted zone, a role, a distribution). So one sees at a glance what is under the
shell and what is not, and a link from under it to outside it is a crossing one can see. On
Google Cloud a network spans regions and its subnets are regional, so the shell stands on the
project and each subnet is its region. Nothing enforces this: it is how the examples are
written and how a reader of a cloud should write.

**D78, 2026-12-22. A machine as one of its group is a kind of its own.**
([`entries`](https://github.com/Eric-Jalal/diorama/blob/5a8ea0fea7e10be352bae6259a3cfdf2fdd503a1/crates/catalog/src/entries.rs#L20)) A kind has one shape. An instance that
stands alone is a server; the same instance as one of an auto scaling group is a unit of that
group's rack. So the catalogue has `AWS::AutoScaling::Instance` and
`compute.googleapis.com/ManagedInstance` for the second, beside the providers' own name for
the first, and `run.googleapis.com/Revision` for a revision of a service. A reader names a
machine by where it found it.

## Tests

- In `crates/catalog/tests/catalog.rs`: every kind is listed once and named in its
  provider's manner; what is written is short, in lower case here, and no two things of one
  cloud are written alike; every purpose is some entry's, and each cloud has something of
  every family; a purpose has one look, and two that share a shape differ in colour; a place
  is ground that packs and opens, a group a rack, a member a unit; a legend holds every kind
  of its provider under its family, named by its purpose; this document lists every kind and
  every purpose as the catalogue has them; each example estate defines no kind the catalogue
  has, has at least thirty-five things of listed kinds and something of every family, every
  parent and every end of a link is there, and every member stands in a group.
- In `crates/model/tests/wire.rs`: a kind's label is read from a line of JSON and left out of
  one when there is none; the world gives the label as what is written, and the name where
  there is none or the kind is unknown; search finds a thing by its kind's label.

## Open

- 2026-12-22: the names were written from knowledge of each provider's list of types and were
  not checked one by one against the lists the providers publish. A wrong one does no harm
  until a reader passes the right one, which then is not found and is drawn as a plain box.
- 2026-12-22: in the example estates a network with two subnets is mostly bare ground, and
  from the home view the things in a subnet are too small to name.
- 2026-12-22: nothing reads AWS or Google Cloud yet. The catalogue says how their things are
  drawn once something does; today a file or a program must say what there is.
- 2026-12-22: the Kubernetes source still names its kinds in its own way (`pod`,
  `deployment`) and shows only what it showed. It does not yet use the catalogue.
- 2026-12-22: the list is what is common, not all there is. A kind that is not listed and
  that no source defines is a plain box.
- 2026-12-22: a place in the list has the size it has when empty; nothing was tried with a
  cloud's real numbers of things.
