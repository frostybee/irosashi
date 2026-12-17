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
