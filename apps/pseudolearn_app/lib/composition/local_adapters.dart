import 'package:supabase/supabase.dart' show SupabaseClient;
import '../data/auth/native_credential_source.dart';
import '../data/auth/session_storage.dart';
import '../data/auth/supabase_account_deletion_gateway.dart';
import '../data/auth/supabase_auth_gateway.dart';
import '../data/auth/supabase_session_persistence.dart';
import '../data/platform/app_links_incoming_link_source.dart';
import '../data/platform/platform_store_review_prompt.dart';
import '../data/platform/platform_text_entry_modality.dart';
import '../data/platform/random_identifier_generator.dart';
import '../data/platform/system_clock.dart';
import '../domain/ports/account_deletion_gateway.dart';
import '../domain/ports/auth_gateway.dart';
import '../domain/ports/clock.dart';
import '../domain/ports/identifier_generator.dart';
import '../domain/ports/incoming_link_source.dart';
import '../domain/ports/store_review_prompt.dart';
import '../domain/ports/text_entry_modality.dart';
import 'sync_composition.dart';

final class AccountServices {
  final AuthGateway authGateway;
  final AccountDeletionGateway deletionGateway;
  final IncomingLinkSource incomingLinks;

  const AccountServices({
    required this.authGateway,
    required this.deletionGateway,
    required this.incomingLinks,
  });
}

final class LocalAdapters {
  final Clock clock;
  final IdentifierGenerator identifiers;
  final StoreReviewPrompt reviewPrompt;
  final TextEntryModality textEntryModality;
  final SupabaseClient supabaseClient;
  final AccountServices account;

  const LocalAdapters({
    required this.clock,
    required this.identifiers,
    required this.reviewPrompt,
    required this.textEntryModality,
    required this.supabaseClient,
    required this.account,
  });
}

LocalAdapters platformAdapters() {
  final client = buildSupabaseClient();
  return LocalAdapters(
    clock: const SystemClock(),
    identifiers: RandomIdentifierGenerator(),
    reviewPrompt: const PlatformStoreReviewPrompt(),
    textEntryModality: const PlatformTextEntryModality(),
    supabaseClient: client,
    account: _platformAccountServices(client),
  );
}

AccountServices _platformAccountServices(SupabaseClient client) {
  final credentialSource = PlatformNativeCredentialSource();
  final sessionPersistence = SupabaseSessionPersistence(
    auth: client.auth,
    storage: const SecureSessionStorage(),
  )..start();
  return AccountServices(
    authGateway: SupabaseAuthGateway(
      client: client,
      sessionPersistence: sessionPersistence,
      credentialSource: credentialSource,
    ),
    deletionGateway: SupabaseAccountDeletionGateway(
      client: client,
      credentialSource: credentialSource,
    ),
    incomingLinks: AppLinksIncomingLinkSource(),
  );
}
