#pragma mark - Section
#if 0
int disabled = 1;
#endif
NSString *s = @"a\n%@ %d";
const char *c = "b\t%s";
@implementation Foo
- (void)bar { NSLog(@"x\n%d", 1); printf("y\t%s", "z"); }
#pragma mark Inner
#if 0
dead();
#endif
@end
std::string t = "q\n%d";
class K { void f() { printf("w\t%s", "v"); } };
