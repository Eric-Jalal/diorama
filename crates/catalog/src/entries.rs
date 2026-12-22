//! The list itself. A kind is named as its provider's own records name it, so that whatever
//! reads those records can pass the name on unchanged:
//!
//! - Kubernetes: `k8s/` and the kind in lower case, with its group after a dot where it has one,
//!   as `kubectl get` takes it (`k8s/deployment.apps`). Argo CD's own kinds are custom resources
//!   of a cluster and are named the same way.
//! - AWS: the resource type of CloudFormation (`AWS::S3::Bucket`).
//! - Google Cloud: the asset type of Cloud Asset Inventory (`storage.googleapis.com/Bucket`).
//!
//! Where a provider has no such name for a thing (a region, a task), the entry is named in the
//! same manner and marked below.

use crate::Provider::{Argo, Aws, Gcp, Kubernetes};
use crate::{Entry, Is, Provider};

const fn e(provider: Provider, id: &'static str, label: &'static str, is: Is) -> Entry {
    Entry { provider, id, label, is }
}

pub static ENTRIES: &[Entry] = &[
    // Kubernetes: what is built in.
    e(Kubernetes, "k8s/cluster", "cluster", Is::Cluster), // not a kind of the API: the cluster itself
    e(Kubernetes, "k8s/namespace", "namespace", Is::Space),
    e(Kubernetes, "k8s/node", "node", Is::Host),
    e(Kubernetes, "k8s/deployment.apps", "deployment", Is::Group),
    e(Kubernetes, "k8s/statefulset.apps", "statefulset", Is::Group),
    e(Kubernetes, "k8s/daemonset.apps", "daemonset", Is::Group),
    e(Kubernetes, "k8s/replicaset.apps", "replicaset", Is::Group),
    e(Kubernetes, "k8s/job.batch", "job", Is::Group),
    e(Kubernetes, "k8s/pod", "pod", Is::Member),
    e(Kubernetes, "k8s/container", "container", Is::Container), // not a kind of the API: a part of a pod
    e(Kubernetes, "k8s/cronjob.batch", "cronjob", Is::Schedule),
    e(Kubernetes, "k8s/service", "service", Is::Balancer),
    e(Kubernetes, "k8s/ingress.networking.k8s.io", "ingress", Is::Gateway),
    e(Kubernetes, "k8s/gateway.gateway.networking.k8s.io", "gateway", Is::Gateway),
    e(Kubernetes, "k8s/networkpolicy.networking.k8s.io", "network policy", Is::Rules),
    e(Kubernetes, "k8s/poddisruptionbudget.policy", "disruption budget", Is::Rules),
    e(Kubernetes, "k8s/persistentvolumeclaim", "pvc", Is::Volume),
    e(Kubernetes, "k8s/persistentvolume", "pv", Is::Volume),
    e(Kubernetes, "k8s/secret", "secret", Is::Secret),
    e(Kubernetes, "k8s/configmap", "configmap", Is::Settings),
    e(Kubernetes, "k8s/storageclass.storage.k8s.io", "storage class", Is::Settings),
    e(Kubernetes, "k8s/customresourcedefinition.apiextensions.k8s.io", "crd", Is::Settings),
    e(Kubernetes, "k8s/serviceaccount", "service account", Is::Identity),
    e(Kubernetes, "k8s/role.rbac.authorization.k8s.io", "role", Is::Permission),
    e(Kubernetes, "k8s/clusterrole.rbac.authorization.k8s.io", "cluster role", Is::Permission),
    e(Kubernetes, "k8s/rolebinding.rbac.authorization.k8s.io", "role binding", Is::Permission),
    e(Kubernetes, "k8s/clusterrolebinding.rbac.authorization.k8s.io", "cluster role binding", Is::Permission),
    e(Kubernetes, "k8s/horizontalpodautoscaler.autoscaling", "hpa", Is::Scaler),
    e(Kubernetes, "k8s/resourcequota", "quota", Is::Watch),
    e(Kubernetes, "k8s/limitrange", "limit range", Is::Watch),
    // Kubernetes: what is often added to it.
    e(Kubernetes, "k8s/certificate.cert-manager.io", "certificate", Is::Identity),
    e(Kubernetes, "k8s/issuer.cert-manager.io", "issuer", Is::Identity),
    e(Kubernetes, "k8s/clusterissuer.cert-manager.io", "cluster issuer", Is::Identity),
    e(Kubernetes, "k8s/externalsecret.external-secrets.io", "external secret", Is::Secret),
    e(Kubernetes, "k8s/servicemonitor.monitoring.coreos.com", "service monitor", Is::Watch),
    e(Kubernetes, "k8s/prometheusrule.monitoring.coreos.com", "prometheus rule", Is::Watch),
    e(Kubernetes, "k8s/scaledobject.keda.sh", "scaled object", Is::Scaler),
    e(Kubernetes, "k8s/kustomization.kustomize.toolkit.fluxcd.io", "kustomization", Is::Plan),
    e(Kubernetes, "k8s/helmrelease.helm.toolkit.fluxcd.io", "helm release", Is::Plan),
    e(Kubernetes, "k8s/gitrepository.source.toolkit.fluxcd.io", "git repository", Is::Registry),
    // Argo: custom resources of a cluster, and two things Argo CD keeps that are not.
    e(Argo, "k8s/application.argoproj.io", "application", Is::Plan),
    e(Argo, "k8s/applicationset.argoproj.io", "application set", Is::Plan),
    e(Argo, "k8s/appproject.argoproj.io", "project", Is::Space),
    e(Argo, "k8s/rollout.argoproj.io", "rollout", Is::Group),
    e(Argo, "k8s/workflow.argoproj.io", "workflow", Is::Pipeline),
    e(Argo, "k8s/cronworkflow.argoproj.io", "cron workflow", Is::Schedule),
    e(Argo, "k8s/workflowtemplate.argoproj.io", "workflow template", Is::Settings),
    e(Argo, "argocd/repository", "repository", Is::Registry), // not a kind: a repository Argo CD reads
    e(Argo, "argocd/cluster", "destination", Is::Cluster),    // not a kind: a cluster Argo CD deploys to
    // AWS: where things are.
    e(Aws, "AWS::Organizations::Organization", "organization", Is::Estate),
    e(Aws, "AWS::Organizations::Account", "account", Is::Estate),
    e(Aws, "AWS::Region", "region", Is::Region), // not a resource type
    e(Aws, "AWS::EC2::VPC", "vpc", Is::Network),
    e(Aws, "AWS::EC2::Subnet", "subnet", Is::Subnet),
    e(Aws, "AWS::EKS::Cluster", "eks cluster", Is::Cluster),
    e(Aws, "AWS::ECS::Cluster", "ecs cluster", Is::Cluster),
    e(Aws, "AWS::ResourceGroups::Group", "resource group", Is::Space),
    // AWS: what runs.
    e(Aws, "AWS::EC2::Instance", "ec2 instance", Is::Machine),
    e(Aws, "AWS::AutoScaling::AutoScalingGroup", "auto scaling group", Is::Group),
    e(Aws, "AWS::EKS::Nodegroup", "node group", Is::Group),
    e(Aws, "AWS::ECS::Service", "ecs service", Is::Group),
    e(Aws, "AWS::AppRunner::Service", "app runner", Is::Group),
    e(Aws, "AWS::ECS::Task", "ecs task", Is::Member), // not a resource type
    e(Aws, "AWS::AutoScaling::Instance", "instance", Is::Member), // not a resource type: a machine as one of its group
    e(Aws, "AWS::Lambda::Function", "lambda", Is::Function),
    e(Aws, "AWS::Scheduler::Schedule", "schedule", Is::Schedule),
    e(Aws, "AWS::Events::Rule", "events rule", Is::Schedule),
    // AWS: what connects.
    e(Aws, "AWS::ElasticLoadBalancingV2::LoadBalancer", "load balancer", Is::Balancer),
    e(Aws, "AWS::ElasticLoadBalancingV2::TargetGroup", "target group", Is::Balancer),
    e(Aws, "AWS::EC2::InternetGateway", "internet gateway", Is::Gateway),
    e(Aws, "AWS::EC2::NatGateway", "nat gateway", Is::Gateway),
    e(Aws, "AWS::EC2::VPNGateway", "vpn gateway", Is::Gateway),
    e(Aws, "AWS::EC2::TransitGateway", "transit gateway", Is::Gateway),
    e(Aws, "AWS::EC2::VPCPeeringConnection", "peering", Is::Gateway),
    e(Aws, "AWS::EC2::VPCEndpoint", "vpc endpoint", Is::Gateway),
    e(Aws, "AWS::ApiGateway::RestApi", "api gateway", Is::Gateway),
    e(Aws, "AWS::ApiGatewayV2::Api", "http api", Is::Gateway),
    e(Aws, "AWS::Route53::HostedZone", "hosted zone", Is::Name),
    e(Aws, "AWS::Route53::RecordSet", "dns record", Is::Name),
    e(Aws, "AWS::CloudFront::Distribution", "cloudfront", Is::Edge),
    e(Aws, "AWS::EC2::SecurityGroup", "security group", Is::Rules),
    e(Aws, "AWS::EC2::NetworkAcl", "network acl", Is::Rules),
    e(Aws, "AWS::WAFv2::WebACL", "web acl", Is::Rules),
    // AWS: what keeps.
    e(Aws, "AWS::RDS::DBInstance", "rds instance", Is::Database),
    e(Aws, "AWS::RDS::DBCluster", "rds cluster", Is::Database),
    e(Aws, "AWS::DynamoDB::Table", "dynamodb table", Is::Database),
    e(Aws, "AWS::ElastiCache::CacheCluster", "elasticache", Is::Cache),
    e(Aws, "AWS::ElastiCache::ReplicationGroup", "replication group", Is::Cache),
    e(Aws, "AWS::MemoryDB::Cluster", "memorydb", Is::Cache),
    e(Aws, "AWS::S3::Bucket", "s3 bucket", Is::Objects),
    e(Aws, "AWS::EC2::Volume", "ebs volume", Is::Volume),
    e(Aws, "AWS::EFS::FileSystem", "efs", Is::Volume),
    e(Aws, "AWS::Redshift::Cluster", "redshift", Is::Warehouse),
    e(Aws, "AWS::OpenSearchService::Domain", "opensearch", Is::Warehouse),
    e(Aws, "AWS::Athena::WorkGroup", "athena", Is::Warehouse),
    e(Aws, "AWS::Logs::LogGroup", "log group", Is::Warehouse),
    e(Aws, "AWS::ECR::Repository", "ecr repository", Is::Registry),
    e(Aws, "AWS::CodeCommit::Repository", "codecommit", Is::Registry),
    // AWS: what passes on.
    e(Aws, "AWS::SQS::Queue", "sqs queue", Is::Queue),
    e(Aws, "AWS::SNS::Topic", "sns topic", Is::Topic),
    e(Aws, "AWS::Kinesis::Stream", "kinesis stream", Is::Topic),
    e(Aws, "AWS::Events::EventBus", "event bus", Is::Topic),
    e(Aws, "AWS::MSK::Cluster", "msk", Is::Topic),
    e(Aws, "AWS::StepFunctions::StateMachine", "state machine", Is::Pipeline),
    e(Aws, "AWS::CodePipeline::Pipeline", "codepipeline", Is::Pipeline),
    e(Aws, "AWS::CodeBuild::Project", "codebuild", Is::Pipeline),
    // AWS: who and what may.
    e(Aws, "AWS::SecretsManager::Secret", "secret", Is::Secret),
    e(Aws, "AWS::KMS::Key", "kms key", Is::Secret),
    e(Aws, "AWS::SSM::Parameter", "parameter", Is::Settings),
    e(Aws, "AWS::AppConfig::Application", "appconfig", Is::Settings),
    e(Aws, "AWS::IAM::Role", "iam role", Is::Identity),
    e(Aws, "AWS::IAM::InstanceProfile", "instance profile", Is::Identity),
    e(Aws, "AWS::CertificateManager::Certificate", "certificate", Is::Identity),
    e(Aws, "AWS::IAM::User", "iam user", Is::Person),
    e(Aws, "AWS::IAM::Group", "iam group", Is::Person),
    e(Aws, "AWS::IAM::ManagedPolicy", "iam policy", Is::Permission),
    // AWS: what steers.
    e(Aws, "AWS::AutoScaling::ScalingPolicy", "scaling policy", Is::Scaler),
    e(Aws, "AWS::ApplicationAutoScaling::ScalableTarget", "scalable target", Is::Scaler),
    e(Aws, "AWS::CloudWatch::Alarm", "alarm", Is::Watch),
    e(Aws, "AWS::CloudFormation::Stack", "stack", Is::Plan),
    // Google Cloud: where things are.
    e(Gcp, "cloudresourcemanager.googleapis.com/Organization", "organization", Is::Estate),
    e(Gcp, "cloudresourcemanager.googleapis.com/Folder", "folder", Is::Estate),
    e(Gcp, "cloudresourcemanager.googleapis.com/Project", "project", Is::Estate),
    e(Gcp, "compute.googleapis.com/Region", "region", Is::Region), // not an asset type
    e(Gcp, "compute.googleapis.com/Network", "vpc network", Is::Network),
    e(Gcp, "compute.googleapis.com/Subnetwork", "subnet", Is::Subnet),
    e(Gcp, "container.googleapis.com/Cluster", "gke cluster", Is::Cluster),
    // Google Cloud: what runs.
    e(Gcp, "compute.googleapis.com/Instance", "vm instance", Is::Machine),
    e(Gcp, "compute.googleapis.com/InstanceGroupManager", "instance group", Is::Group),
    e(Gcp, "container.googleapis.com/NodePool", "node pool", Is::Group),
    e(Gcp, "run.googleapis.com/Service", "cloud run", Is::Group),
    e(Gcp, "run.googleapis.com/Job", "cloud run job", Is::Group),
    e(Gcp, "appengine.googleapis.com/Service", "app engine", Is::Group),
    e(Gcp, "compute.googleapis.com/ManagedInstance", "instance", Is::Member), // not an asset type: a machine as one of its group
    e(Gcp, "run.googleapis.com/Revision", "revision", Is::Member),
    e(Gcp, "cloudfunctions.googleapis.com/Function", "cloud function", Is::Function),
    e(Gcp, "cloudscheduler.googleapis.com/Job", "scheduler job", Is::Schedule),
    // Google Cloud: what connects.
    e(Gcp, "compute.googleapis.com/ForwardingRule", "load balancer", Is::Balancer),
    e(Gcp, "compute.googleapis.com/BackendService", "backend service", Is::Balancer),
    e(Gcp, "compute.googleapis.com/Router", "cloud router", Is::Gateway),
    e(Gcp, "compute.googleapis.com/VpnGateway", "vpn gateway", Is::Gateway),
    e(Gcp, "compute.googleapis.com/VpnTunnel", "vpn tunnel", Is::Gateway),
    e(Gcp, "compute.googleapis.com/InterconnectAttachment", "interconnect", Is::Gateway),
    e(Gcp, "apigateway.googleapis.com/Gateway", "api gateway", Is::Gateway),
    e(Gcp, "vpcaccess.googleapis.com/Connector", "vpc connector", Is::Gateway),
    e(Gcp, "dns.googleapis.com/ManagedZone", "dns zone", Is::Name),
    e(Gcp, "compute.googleapis.com/Firewall", "firewall rule", Is::Rules),
    e(Gcp, "compute.googleapis.com/SecurityPolicy", "cloud armor", Is::Rules),
    // Google Cloud: what keeps.
    e(Gcp, "sqladmin.googleapis.com/Instance", "cloud sql", Is::Database),
    e(Gcp, "spanner.googleapis.com/Instance", "spanner", Is::Database),
    e(Gcp, "firestore.googleapis.com/Database", "firestore", Is::Database),
    e(Gcp, "bigtableadmin.googleapis.com/Instance", "bigtable", Is::Database),
    e(Gcp, "redis.googleapis.com/Instance", "memorystore", Is::Cache),
    e(Gcp, "storage.googleapis.com/Bucket", "gcs bucket", Is::Objects),
    e(Gcp, "compute.googleapis.com/Disk", "disk", Is::Volume),
    e(Gcp, "file.googleapis.com/Instance", "filestore", Is::Volume),
    e(Gcp, "bigquery.googleapis.com/Dataset", "bigquery dataset", Is::Warehouse),
    e(Gcp, "logging.googleapis.com/LogBucket", "log bucket", Is::Warehouse),
    e(Gcp, "artifactregistry.googleapis.com/Repository", "artifact registry", Is::Registry),
    // Google Cloud: what passes on.
    e(Gcp, "pubsub.googleapis.com/Topic", "pub/sub topic", Is::Topic),
    e(Gcp, "pubsub.googleapis.com/Subscription", "subscription", Is::Queue),
    e(Gcp, "cloudtasks.googleapis.com/Queue", "tasks queue", Is::Queue),
    e(Gcp, "workflows.googleapis.com/Workflow", "workflow", Is::Pipeline),
    // Google Cloud: who and what may.
    e(Gcp, "secretmanager.googleapis.com/Secret", "secret", Is::Secret),
    e(Gcp, "cloudkms.googleapis.com/CryptoKey", "kms key", Is::Secret),
    e(Gcp, "iam.googleapis.com/ServiceAccount", "service account", Is::Identity),
    e(Gcp, "certificatemanager.googleapis.com/Certificate", "certificate", Is::Identity),
    e(Gcp, "iam.googleapis.com/Role", "iam role", Is::Permission),
    // Google Cloud: what steers.
    e(Gcp, "compute.googleapis.com/Autoscaler", "autoscaler", Is::Scaler),
    e(Gcp, "monitoring.googleapis.com/AlertPolicy", "alert policy", Is::Watch),
];
