## ADDED Requirements

### Requirement: Send checked images on the subscription route

Kuru SHALL recognize PNG, JPEG, WebP and static GIF by content under independent encoded and decoded limits. It SHALL preserve proportions and disclose any resizing. Subscription user and checked tool-result images SHALL be native visual inputs. A known model incompatibility, count or payload excess, animation, invalid data and unsupported roles MUST fail locally without disclosing the bytes in errors.

#### Scenario: A bounded decoded image

- **WHEN** a valid input exceeds the output side limit within the file and decoded bounds
- **THEN** preparation reports the source and resulting dimensions, applies orientation and retains the resulting pixels in the typed image block

#### Scenario: Ordinary and continued input

- **WHEN** an image in an ordered user message or an associated successful function result reaches an eligible subscription request
- **THEN** the provider receives an image object at the correct position on that request, and subsequent continuations retain it without exposing it to another actor or as encoded text

#### Scenario: Sourced limits

- **WHEN** the selected model expressly excludes image input or the complete request exceeds its image count or payload ceiling
- **THEN** dispatch is refused with the distinct cause and no attempted inference, while unknown capabilities remain preserved and absence alone does not refuse a valid request
