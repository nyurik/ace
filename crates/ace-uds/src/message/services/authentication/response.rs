use ace_macros::FrameCodec;
use automotive_diag::uds::{AuthenticationReturnParameterByte, AuthenticationSubFunction};

use crate::UdsError;

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub enum AuthenticationResponse<'a> {
    #[frame(id = AuthenticationSubFunction::DeAuthenticate)]
    DeAuthenticateResponse(DeAuthenticateResponse),
    #[frame(id = AuthenticationSubFunction::VerifyCertificateUnidirectional)]
    VerifyCertificateUnidirectionalResponse(VerifyCertificateUnidirectionalResponse<'a>),
    #[frame(id = AuthenticationSubFunction::VerifyCertificateBidirectional)]
    VerifyCertificateBidirectionalResponse(VerifyCertificateBidirectionalResponse<'a>),
    #[frame(id = AuthenticationSubFunction::ProofOfOwnership)]
    ProofOfOwnershipResponse(ProofOfOwnershipResponse<'a>),
    #[frame(id = AuthenticationSubFunction::TransmitCertificate)]
    TransmitCertificateResponse(TransmitCertificateResponse),
    #[frame(id = AuthenticationSubFunction::RequestChallengeForAuthentication)]
    RequestChallengeForAuthenticationResponse(RequestChallengeForAuthenticationResponse<'a>),
    #[frame(id = AuthenticationSubFunction::VerifyProofOfOwnershipUnidirectional)]
    VerifyProofOfOwnershipUnidirectionalResponse(VerifyProofOfOwnershipUnidirectionalResponse<'a>),
    #[frame(id = AuthenticationSubFunction::VerifyProofOfOwnershipBidirectional)]
    VerifyProofOfOwnershipBidirectionalResponse(VerifyProofOfOwnershipBidirectionalResponse<'a>),
    #[frame(id = AuthenticationSubFunction::AuthenticationConfiguration)]
    AuthenticationConfigurationResponse(AuthenticationConfigurationResponse),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct DeAuthenticateResponse {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct VerifyCertificateUnidirectionalResponse<'a> {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
    pub length_of_challenge_server: u16,
    #[frame(length = "length_of_challenge_server as usize")]
    pub challenge_server: &'a [u8],
    pub length_of_ephemeral_public_key_server: u16,
    #[frame(length = "length_of_ephemeral_public_key_server as usize")]
    pub ephemeral_public_key_server: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct VerifyCertificateBidirectionalResponse<'a> {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
    pub length_of_challenge_server: u16,
    #[frame(length = "length_of_challenge_server as usize")]
    pub challenge_server: &'a [u8],
    pub length_of_certificate_server: u16,
    #[frame(length = "length_of_certificate_server as usize")]
    pub certificate_server: &'a [u8],
    pub length_of_proof_of_ownership_server: u16,
    #[frame(length = "length_of_proof_of_ownership_server as usize")]
    pub proof_of_ownership_server: &'a [u8],
    pub length_of_ephemeral_public_key_server: u16,
    #[frame(length = "length_of_ephemeral_public_key_server as usize")]
    pub ephemeral_public_key_server: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct ProofOfOwnershipResponse<'a> {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
    pub length_of_session_key_info: u16,
    #[frame(length = "length_of_session_key_info as usize")]
    pub session_key_info: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct TransmitCertificateResponse {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct RequestChallengeForAuthenticationResponse<'a> {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
    pub algorithm_indicator: [u8; 16],
    pub length_of_challenge_server: u16,
    #[frame(length = "length_of_challenge_server as usize")]
    pub challenge_server: &'a [u8],
    pub length_of_needed_additional_parameter: u16,
    #[frame(length = "length_of_needed_additional_parameter as usize")]
    pub needed_additional_parameter: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct VerifyProofOfOwnershipUnidirectionalResponse<'a> {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
    pub algorithm_indicator: [u8; 16],
    pub length_of_session_key_info: u16,
    #[frame(length = "length_of_session_key_info as usize")]
    pub session_key_info: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct VerifyProofOfOwnershipBidirectionalResponse<'a> {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
    pub algorithm_indicator: [u8; 16],
    pub length_of_proof_of_ownership_server: u16,
    #[frame(length = "length_of_proof_of_ownership_server as usize")]
    pub proof_of_ownership_server: &'a [u8],
    pub length_of_session_key_info: u16,
    #[frame(length = "length_of_session_key_info as usize")]
    pub session_key_info: &'a [u8],
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, FrameCodec)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
#[frame(error = UdsError)]
pub struct AuthenticationConfigurationResponse {
    pub authentication_return_parameter: AuthenticationReturnParameterByte,
}
